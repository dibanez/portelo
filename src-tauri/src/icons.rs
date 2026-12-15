//! Service icons: discovery from the service's own web page, validation and
//! an on-disk cache (`<data dir>/icons/<service id>.<ext>`).
//!
//! Catalog services ship their logo with the UI; this module covers the rest
//! (self-hosted panels, "other" services, catalog brands without a bundled
//! logo). Icons are handed to the UI as `data:` URLs, so the UI never loads
//! remote resources itself.

use std::{
    collections::HashMap,
    fs,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use base64::{engine::general_purpose::STANDARD, Engine};
use url::Url;

const ICONS_DIR: &str = "icons";
const LOGOS_DIR: &str = "workspace-logos";
/// Icons chosen by the user for services; they win over downloaded ones.
const CUSTOM_ICONS_DIR: &str = "custom-icons";
const MAX_HTML_BYTES: usize = 2 * 1024 * 1024;
const MAX_ICON_BYTES: usize = 512 * 1024;
/// Largest workspace logo accepted, in bytes.
pub const MAX_LOGO_BYTES: usize = MAX_ICON_BYTES;
const MAX_CANDIDATES: usize = 5;
/// Some sites only serve their real page (and icons) to browsers.
const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";

/// Image formats accepted as icons, detected from the bytes (never trusting
/// the server's content type).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconFormat {
    Png,
    Ico,
    Svg,
    Jpeg,
    Gif,
    Webp,
}

impl IconFormat {
    pub fn sniff(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(&[0, 0, 1, 0]) {
            Some(Self::Ico)
        } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            Some(Self::Jpeg)
        } else if bytes.starts_with(b"GIF8") {
            Some(Self::Gif)
        } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Some(Self::Webp)
        } else {
            let head =
                String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).to_ascii_lowercase();
            head.contains("<svg").then_some(Self::Svg)
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Ico => "ico",
            Self::Svg => "svg",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
            Self::Webp => "webp",
        }
    }

    fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Ico => "image/x-icon",
            Self::Svg => "image/svg+xml",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
        }
    }

    fn from_extension(ext: &str) -> Option<Self> {
        [
            Self::Png,
            Self::Ico,
            Self::Svg,
            Self::Jpeg,
            Self::Gif,
            Self::Webp,
        ]
        .into_iter()
        .find(|f| f.extension() == ext)
    }
}

/// An icon declared by a page, with a score (roughly its pixel size).
#[derive(Debug, PartialEq)]
pub struct IconCandidate {
    pub url: Url,
    pub score: u32,
}

/// Extracts icon links from an HTML document, best first. `mask-icon`
/// (monochrome Safari pinned-tab icons) is ignored.
pub fn icon_candidates(html: &str, base: &Url) -> Vec<IconCandidate> {
    let lower = html.to_ascii_lowercase();
    let mut candidates = Vec::new();
    let mut from = 0;
    while let Some(start) = lower[from..].find("<link").map(|i| i + from) {
        let end = lower[start..].find('>').map_or(lower.len(), |i| i + start);
        from = end;
        // Attribute values keep their original case (URLs are case sensitive).
        let attrs = parse_attributes(&html[start + 5..end]);
        let rel = attrs
            .get("rel")
            .map(|r| r.to_ascii_lowercase())
            .unwrap_or_default();
        let rels: Vec<&str> = rel.split_ascii_whitespace().collect();
        let is_touch = rels.iter().any(|r| r.starts_with("apple-touch-icon"));
        if !(is_touch || rels.contains(&"icon")) {
            continue;
        }
        let Some(url) = attrs.get("href").and_then(|h| base.join(h.trim()).ok()) else {
            continue;
        };
        if !matches!(url.scheme(), "http" | "https") {
            continue;
        }
        let is_svg = attrs.get("type").is_some_and(|t| t.contains("svg"))
            || url.path().to_ascii_lowercase().ends_with(".svg");
        let declared = attrs.get("sizes").map(|s| largest_size(s)).unwrap_or(0);
        let score = if is_svg {
            512
        } else if declared > 0 {
            declared
        } else if is_touch {
            180
        } else {
            16
        };
        candidates.push(IconCandidate { url, score });
    }
    // Stable sort: ties keep document order.
    candidates.sort_by_key(|c| std::cmp::Reverse(c.score));
    candidates.dedup_by(|a, b| a.url == b.url);
    candidates
}

/// Largest dimension in a `sizes` attribute ("16x16 32x32", "any").
fn largest_size(sizes: &str) -> u32 {
    sizes
        .split_ascii_whitespace()
        .filter_map(|s| {
            if s.eq_ignore_ascii_case("any") {
                return Some(512);
            }
            let lower = s.to_ascii_lowercase();
            let (width, _) = lower.split_once('x')?;
            width.parse().ok()
        })
        .max()
        .unwrap_or(0)
}

/// Minimal HTML attribute parser for the inside of a start tag.
fn parse_attributes(tag: &str) -> HashMap<String, String> {
    let mut attrs = HashMap::new();
    let chars: Vec<char> = tag.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && (chars[i].is_whitespace() || chars[i] == '/') {
            i += 1;
        }
        let name_start = i;
        while i < chars.len() && !chars[i].is_whitespace() && !matches!(chars[i], '=' | '/') {
            i += 1;
        }
        let name: String = chars[name_start..i]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < chars.len() && chars[i] == '=' {
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            if i < chars.len() && matches!(chars[i], '"' | '\'') {
                let quote = chars[i];
                i += 1;
                let start = i;
                while i < chars.len() && chars[i] != quote {
                    i += 1;
                }
                value = chars[start..i].iter().collect();
                i += 1;
            } else {
                let start = i;
                while i < chars.len() && !chars[i].is_whitespace() {
                    i += 1;
                }
                value = chars[start..i].iter().collect();
            }
        }
        if !name.is_empty() {
            attrs.entry(name).or_insert(value);
        }
    }
    attrs
}

/// Addresses a public page must never make Portelo request: loopback,
/// private, link-local, carrier-grade NAT, unspecified and similar ranges.
pub fn is_internal_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_internal_v4(v4),
        IpAddr::V6(v6) => is_internal_v6(v6),
    }
}

fn is_internal_v6(ip: Ipv6Addr) -> bool {
    let seg = ip.segments();
    let v4_from =
        |hi: u16, lo: u16| Ipv4Addr::new((hi >> 8) as u8, hi as u8, (lo >> 8) as u8, lo as u8);
    // Embedded IPv4: mapped ::ffff:a.b.c.d, compatible ::a.b.c.d (::/96),
    // NAT64 64:ff9b::/96 and 6to4 2002:AABB:CCDD::/16.
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_internal_v4(v4);
    }
    if seg[..6] == [0; 6] && !ip.is_loopback() && !ip.is_unspecified() {
        return is_internal_v4(v4_from(seg[6], seg[7]));
    }
    if seg[0] == 0x64 && seg[1] == 0xff9b && seg[2..6] == [0; 4] {
        return is_internal_v4(v4_from(seg[6], seg[7]));
    }
    if seg[0] == 0x2002 {
        return is_internal_v4(v4_from(seg[1], seg[2]));
    }
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (seg[0] == 0x64 && seg[1] == 0xff9b && seg[2] == 1) // local-use NAT64 64:ff9b:1::/48
        || (seg[0] & 0xfe00) == 0xfc00 // unique local fc00::/7
        || (seg[0] & 0xffc0) == 0xfe80 // link-local fe80::/10
        || (seg[0] & 0xffc0) == 0xfec0 // site-local fec0::/10 (deprecated)
}

fn is_internal_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || a == 0
        || (a == 100 && (64..128).contains(&b)) // carrier-grade NAT 100.64/10
}

/// Host names that always mean the local network.
fn is_internal_name(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host == "localhost"
        || [".localhost", ".local", ".lan", ".internal", ".home.arpa"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
}

/// Whether the service page itself lives on the local network. Only then may
/// icon requests reach internal addresses.
async fn page_is_internal(page: &Url) -> bool {
    match page.host() {
        Some(url::Host::Ipv4(ip)) => is_internal_ip(IpAddr::V4(ip)),
        Some(url::Host::Ipv6(ip)) => is_internal_ip(IpAddr::V6(ip)),
        Some(url::Host::Domain(name)) => {
            if is_internal_name(name) {
                return true;
            }
            // Internal only if every address is: a public name that also
            // publishes one private address must not unlock the network.
            let Ok(addrs) = tokio::net::lookup_host((name, 0)).await else {
                return false;
            };
            let addrs: Vec<_> = addrs.collect();
            !addrs.is_empty() && addrs.iter().all(|a| is_internal_ip(a.ip()))
        }
        None => false,
    }
}

/// HTTP client for icon discovery. Without `allow_internal`, internal
/// addresses are unreachable: filtered at DNS resolution (covering redirects
/// and DNS rebinding) and refused as IP literals or local names on every
/// redirect hop.
fn build_client(allow_internal: bool) -> Option<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 5 {
                attempt.stop()
            } else if !allow_internal && targets_internal_host(attempt.url()) {
                attempt.error("redirect to an internal address")
            } else {
                attempt.follow()
            }
        }));
    if !allow_internal {
        builder = builder.dns_resolver(Arc::new(PublicOnlyResolver));
    }
    // Never use a proxy: it would resolve names past the filter, and the
    // peer address checked after the page load would be the proxy's.
    builder.no_proxy().build().ok()
}

/// True if a request to `url` must be refused for a public service: an IP
/// literal or well-known local name pointing at the local network. Names
/// are additionally filtered when resolved (see `PublicOnlyResolver`).
fn targets_internal_host(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Ipv4(ip)) => is_internal_ip(IpAddr::V4(ip)),
        Some(url::Host::Ipv6(ip)) => is_internal_ip(IpAddr::V6(ip)),
        Some(url::Host::Domain(name)) => is_internal_name(name),
        None => true,
    }
}

/// DNS resolver that drops internal addresses, so neither declared icon
/// URLs, redirects nor DNS rebinding can reach the local network.
struct PublicOnlyResolver;

impl reqwest::dns::Resolve for PublicOnlyResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let addrs: Vec<_> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|a| !is_internal_ip(a.ip()))
                .collect();
            if addrs.is_empty() {
                return Err(format!("{host} only resolves to internal addresses").into());
            }
            Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

/// Downloads the best icon of a web page: declared icons first, then
/// `/favicon.ico`. Returns `None` when nothing usable is found.
///
/// For a public service, no request (including redirects) may reach an
/// internal address: a remote page must not make Portelo probe the user's
/// network. A service that itself runs on the local network keeps access
/// to internal hosts, since its icons usually live there too.
pub async fn discover(page: &Url) -> Option<(Vec<u8>, IconFormat)> {
    let page_internal = page_is_internal(page).await;
    let client = build_client(page_internal)?;

    let mut candidates = Vec::new();
    let mut final_url = page.clone();
    // Whether the server that actually answered with the page is internal.
    let mut peer_internal = false;
    match client
        .get(page.clone())
        .header("Accept", "text/html,*/*")
        .send()
        .await
    {
        Ok(response) => {
            final_url = response.url().clone();
            peer_internal = response
                .remote_addr()
                .is_some_and(|a| is_internal_ip(a.ip()));
            if let Some(body) = read_limited(response, MAX_HTML_BYTES).await {
                candidates = icon_candidates(&String::from_utf8_lossy(&body), &final_url);
            }
        }
        Err(e) => log::info!("icon discovery: cannot load page: {e}"),
    }
    // Icons may only reach internal hosts if the page that declared them was
    // really served from the local network: decided from the address of the
    // connection (after redirects), not from a separate DNS lookup that a
    // rebinding domain could answer differently. A service redirecting to a
    // public page cannot let that page point at the local network.
    let allow_internal = page_internal && peer_internal;
    let client = if allow_internal == page_internal {
        client
    } else {
        build_client(allow_internal)?
    };
    let mut urls: Vec<Url> = candidates
        .into_iter()
        .map(|c| c.url)
        .take(MAX_CANDIDATES)
        .collect();
    for base in [&final_url, page] {
        if let Ok(fallback) = base.join("/favicon.ico") {
            if !urls.contains(&fallback) {
                urls.push(fallback);
            }
        }
    }

    if !allow_internal {
        urls.retain(|url| !targets_internal_host(url));
    }
    for url in urls {
        let Ok(response) = client
            .get(url.clone())
            .header("Accept", "image/*,*/*")
            .send()
            .await
        else {
            continue;
        };
        if !response.status().is_success() {
            continue;
        }
        if let Some(bytes) = read_limited(response, MAX_ICON_BYTES).await {
            if let Some(format) = IconFormat::sniff(&bytes) {
                return Some((bytes, format));
            }
        }
    }
    None
}

/// Reads a response body, giving up if it is larger than `limit`.
async fn read_limited(mut response: reqwest::Response, limit: usize) -> Option<Vec<u8>> {
    if response
        .content_length()
        .is_some_and(|len| len as usize > limit)
    {
        return None;
    }
    let mut body = Vec::new();
    while let Ok(Some(chunk)) = response.chunk().await {
        body.extend_from_slice(&chunk);
        if body.len() > limit {
            return None;
        }
    }
    Some(body)
}

fn icons_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(ICONS_DIR)
}

fn logos_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(LOGOS_DIR)
}

/// Stores a service icon, replacing any previous one, and returns its data URL.
pub fn save(
    data_dir: &Path,
    service_id: &str,
    bytes: &[u8],
    format: IconFormat,
) -> std::io::Result<String> {
    save_in(&icons_dir(data_dir), service_id, bytes, format)
}

pub fn remove(data_dir: &Path, service_id: &str) {
    remove_in(&icons_dir(data_dir), service_id);
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn exists(data_dir: &Path, service_id: &str) -> bool {
    load_in(&icons_dir(data_dir), service_id).is_some()
}

/// Data URLs of the stored icons of the given services.
pub fn load_all<'a>(
    data_dir: &Path,
    service_ids: impl Iterator<Item = &'a str>,
) -> HashMap<String, String> {
    load_all_in(&icons_dir(data_dir), service_ids)
}

/// Validates and stores a logo chosen by the user for a workspace, replacing
/// any previous one. The format is detected from the bytes, never from the
/// file name. Returns the logo as a data URL.
pub fn save_logo(data_dir: &Path, workspace_id: &str, bytes: &[u8]) -> Result<String, LogoError> {
    save_user_image(&logos_dir(data_dir), workspace_id, bytes)
}

/// Validates and stores an icon chosen by the user for a service (same
/// rules as workspace logos). Returns it as a data URL.
pub fn save_custom(data_dir: &Path, service_id: &str, bytes: &[u8]) -> Result<String, LogoError> {
    save_user_image(&data_dir.join(CUSTOM_ICONS_DIR), service_id, bytes)
}

pub fn remove_custom(data_dir: &Path, service_id: &str) {
    remove_in(&data_dir.join(CUSTOM_ICONS_DIR), service_id);
}

/// Data URLs of the icons chosen for the given services.
pub fn load_custom<'a>(
    data_dir: &Path,
    service_ids: impl Iterator<Item = &'a str>,
) -> HashMap<String, String> {
    load_all_in(&data_dir.join(CUSTOM_ICONS_DIR), service_ids)
}

/// Gives a copy of a service the icons of the original: the one chosen by
/// the user and the one found on the web. Missing ones are skipped.
pub fn copy(data_dir: &Path, from: &str, to: &str) {
    for dir in [icons_dir(data_dir), data_dir.join(CUSTOM_ICONS_DIR)] {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.file_stem().is_some_and(|stem| stem == from) {
                let Some(extension) = path.extension().and_then(|e| e.to_str()) else {
                    continue;
                };
                if let Err(e) = fs::copy(&path, dir.join(format!("{to}.{extension}"))) {
                    log::warn!("cannot copy the icon of service {from}: {e}");
                }
            }
        }
    }
}

fn save_user_image(dir: &Path, id: &str, bytes: &[u8]) -> Result<String, LogoError> {
    if bytes.len() > MAX_LOGO_BYTES {
        return Err(LogoError::TooLarge);
    }
    let format = IconFormat::sniff(bytes).ok_or(LogoError::Unsupported)?;
    save_in(dir, id, bytes, format).map_err(LogoError::Io)
}

pub fn remove_logo(data_dir: &Path, workspace_id: &str) {
    remove_in(&logos_dir(data_dir), workspace_id);
}

/// Data URLs of the stored logos of the given workspaces.
pub fn load_logos<'a>(
    data_dir: &Path,
    workspace_ids: impl Iterator<Item = &'a str>,
) -> HashMap<String, String> {
    load_all_in(&logos_dir(data_dir), workspace_ids)
}

#[derive(Debug)]
pub enum LogoError {
    TooLarge,
    Unsupported,
    Io(std::io::Error),
}

fn save_in(dir: &Path, id: &str, bytes: &[u8], format: IconFormat) -> std::io::Result<String> {
    fs::create_dir_all(dir)?;
    remove_in(dir, id);
    fs::write(dir.join(format!("{id}.{}", format.extension())), bytes)?;
    Ok(data_url(bytes, format))
}

fn remove_in(dir: &Path, id: &str) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.file_stem().is_some_and(|stem| stem == id) {
            let _ = fs::remove_file(path);
        }
    }
}

fn load_in(dir: &Path, id: &str) -> Option<String> {
    let entries = fs::read_dir(dir).ok()?;
    entries.flatten().find_map(|entry| {
        let path = entry.path();
        if path.file_stem()? != id {
            return None;
        }
        let format = IconFormat::from_extension(path.extension()?.to_str()?)?;
        let bytes = fs::read(&path).ok()?;
        (IconFormat::sniff(&bytes) == Some(format)).then(|| data_url(&bytes, format))
    })
}

fn load_all_in<'a>(dir: &Path, ids: impl Iterator<Item = &'a str>) -> HashMap<String, String> {
    ids.filter_map(|id| load_in(dir, id).map(|data| (id.to_string(), data)))
        .collect()
}

fn data_url(bytes: &[u8], format: IconFormat) -> String {
    format!("data:{};base64,{}", format.mime(), STANDARD.encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Url {
        Url::parse("https://grafana.example.com/login").unwrap()
    }

    #[test]
    fn copies_the_icons_of_a_service() {
        let dir = std::env::temp_dir().join(format!("portelo-icons-{}", uuid::Uuid::new_v4()));
        let png = b"\x89PNG\r\n\x1a\n0000";
        save(&dir, "a", png, IconFormat::Png).unwrap();
        save_custom(&dir, "a", png).unwrap();
        copy(&dir, "a", "b");
        assert!(exists(&dir, "b"));
        assert!(load_custom(&dir, ["b"].into_iter()).contains_key("b"));
        // Nothing to copy is not an error.
        copy(&dir, "missing", "c");
        assert!(!exists(&dir, "c"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn finds_and_ranks_icons() {
        let html = r##"
            <html><head>
            <LINK rel="icon" type="image/png" href="/public/fav32.png">
            <link rel='apple-touch-icon' sizes="180x180" href="https://cdn.example.com/Touch.png" />
            <link rel="mask-icon" href="/mask.svg" color="#F05A28">
            <link rel="shortcut icon" sizes="16x16 48x48" href="img/favicon-48.png">
            <link rel="stylesheet" href="/app.css">
            <link
              rel="icon"
              href="data:image/png;base64,AAAA">
            </head></html>"##;
        let urls: Vec<(String, u32)> = icon_candidates(html, &base())
            .into_iter()
            .map(|c| (c.url.to_string(), c.score))
            .collect();
        assert_eq!(
            urls,
            [
                ("https://cdn.example.com/Touch.png".to_string(), 180),
                (
                    "https://grafana.example.com/img/favicon-48.png".to_string(),
                    48
                ),
                (
                    "https://grafana.example.com/public/fav32.png".to_string(),
                    16
                ),
            ]
        );
    }

    #[test]
    fn prefers_svg_and_handles_unquoted_attributes() {
        let html =
            r#"<link rel=icon href=/icon.svg><link rel="apple-touch-icon" href="/apple.png">"#;
        let first = icon_candidates(html, &base()).remove(0);
        assert_eq!(first.url.as_str(), "https://grafana.example.com/icon.svg");
    }

    #[test]
    fn classifies_internal_addresses() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:192.168.1.1",
        ] {
            assert!(
                is_internal_ip(ip.parse().unwrap()),
                "{ip} should be internal"
            );
        }
        // IPv6 forms that embed an internal IPv4, and other non-public ranges.
        for ip in [
            "::127.0.0.1",
            "::a00:1",
            "64:ff9b::a00:1",
            "64:ff9b:1::1",
            "2002:c0a8:101::1",
            "fec0::1",
            "ff02::1",
            "224.0.0.1",
        ] {
            assert!(
                is_internal_ip(ip.parse().unwrap()),
                "{ip} should be internal"
            );
        }
        for ip in [
            "8.8.8.8",
            "151.101.1.1",
            "2606:4700::1111",
            "100.128.0.1",
            "64:ff9b::808:808",
            "2002:808:808::1",
        ] {
            assert!(
                !is_internal_ip(ip.parse().unwrap()),
                "{ip} should be public"
            );
        }
    }

    #[test]
    fn refuses_internal_targets_for_public_pages() {
        for url in [
            "http://192.168.1.1/admin",
            "http://[::1]:8080/",
            "http://localhost:3000/favicon.ico",
            "http://router.lan/",
            "http://printer.local/icon.png",
        ] {
            assert!(targets_internal_host(&Url::parse(url).unwrap()), "{url}");
        }
        assert!(!targets_internal_host(
            &Url::parse("https://a.slack-edge.com/favicon.png").unwrap()
        ));
    }

    #[test]
    fn sniffs_formats() {
        assert_eq!(
            IconFormat::sniff(b"\x89PNG\r\n\x1a\nrest"),
            Some(IconFormat::Png)
        );
        assert_eq!(IconFormat::sniff(&[0, 0, 1, 0, 1]), Some(IconFormat::Ico));
        assert_eq!(
            IconFormat::sniff(br#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg"/>"#),
            Some(IconFormat::Svg)
        );
        assert_eq!(IconFormat::sniff(b"<!doctype html><html>"), None);
    }

    #[test]
    fn stores_and_replaces_icons() {
        let dir = std::env::temp_dir().join(format!("portelo-icons-{}", uuid::Uuid::new_v4()));
        let png = b"\x89PNG\r\n\x1a\nfake";
        save(&dir, "svc", png, IconFormat::Png).unwrap();
        assert!(exists(&dir, "svc"));
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#;
        let url = save(&dir, "svc", svg, IconFormat::Svg).unwrap();
        assert!(url.starts_with("data:image/svg+xml;base64,"));
        let all = load_all(&dir, ["svc", "missing"].into_iter());
        assert_eq!(all.len(), 1);
        assert_eq!(all["svc"], url);
        assert_eq!(fs::read_dir(icons_dir(&dir)).unwrap().count(), 1);
        remove(&dir, "svc");
        assert!(!exists(&dir, "svc"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn validates_workspace_logos() {
        let dir = std::env::temp_dir().join(format!("portelo-logos-{}", uuid::Uuid::new_v4()));
        assert!(matches!(
            save_logo(&dir, "ws", b"<html>not an image</html>"),
            Err(LogoError::Unsupported)
        ));
        let mut huge = b"\x89PNG\r\n\x1a\n".to_vec();
        huge.resize(MAX_ICON_BYTES + 1, 0);
        assert!(matches!(
            save_logo(&dir, "ws", &huge),
            Err(LogoError::TooLarge)
        ));
        let url = save_logo(&dir, "ws", b"\x89PNG\r\n\x1a\nfake").unwrap();
        assert!(url.starts_with("data:image/png;base64,"));
        assert_eq!(load_logos(&dir, ["ws"].into_iter())["ws"], url);
        // Workspace logos never mix with service icons.
        assert!(load_all(&dir, ["ws"].into_iter()).is_empty());
        remove_logo(&dir, "ws");
        assert!(load_logos(&dir, ["ws"].into_iter()).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    /// Minimal HTTP server on 127.0.0.1 serving fixed responses by path.
    fn serve(routes: Vec<(&'static str, &'static str, Vec<u8>)>) -> Url {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                // Skip the request headers.
                let mut header = String::new();
                while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
                    header.clear();
                }
                let mut stream = stream;
                match routes.iter().find(|(p, _, _)| *p == path) {
                    Some((_, content_type, body)) => {
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(body);
                    }
                    None => {
                        let _ = stream.write_all(
                            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        );
                    }
                }
            }
        });
        Url::parse(&format!("http://{addr}/")).unwrap()
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n-test-icon";

    #[test]
    fn discovers_the_declared_icon_of_an_internal_service() {
        let page = br#"<html><head><link rel="icon" href="/static/logo.png"></head></html>"#;
        let base = serve(vec![
            ("/", "text/html", page.to_vec()),
            ("/static/logo.png", "image/png", PNG.to_vec()),
        ]);
        let found = tauri::async_runtime::block_on(discover(&base));
        assert_eq!(found, Some((PNG.to_vec(), IconFormat::Png)));
    }

    #[test]
    fn skips_candidates_that_are_not_images_and_falls_back_to_favicon() {
        let page = br#"<link rel="icon" href="/fake.png">"#;
        let ico = [0u8, 0, 1, 0, 1, 0, 16, 16].to_vec();
        let base = serve(vec![
            ("/", "text/html", page.to_vec()),
            // Claims to be a PNG, but the bytes are HTML.
            ("/fake.png", "image/png", b"<html>login</html>".to_vec()),
            ("/favicon.ico", "image/x-icon", ico.clone()),
        ]);
        let found = tauri::async_runtime::block_on(discover(&base));
        assert_eq!(found, Some((ico, IconFormat::Ico)));
    }

    #[test]
    fn rejects_oversized_icons() {
        let mut huge = PNG.to_vec();
        huge.resize(MAX_ICON_BYTES + 1, 0);
        let page = br#"<link rel="icon" href="/huge.png">"#;
        let base = serve(vec![
            ("/", "text/html", page.to_vec()),
            ("/huge.png", "image/png", huge),
        ]);
        assert_eq!(tauri::async_runtime::block_on(discover(&base)), None);
    }

    #[test]
    fn gives_up_when_the_site_is_unreachable() {
        // Port 9 (discard) is closed on test machines.
        let url = Url::parse("http://127.0.0.1:9/").unwrap();
        assert_eq!(tauri::async_runtime::block_on(discover(&url)), None);
    }
}
