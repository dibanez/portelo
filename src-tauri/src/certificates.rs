//! Certificates the user chose to trust for one service.
//!
//! A service whose server has a certificate the web engine rejects
//! (self-signed, expired, for another name...) fails to load. The user can
//! then trust that exact certificate, identified by its SHA-256 fingerprint,
//! for that host and only inside that service. Any other certificate, even
//! for the same host, is still rejected.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// A certificate trusted for one host of a service.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrustedCertificate {
    pub host: String,
    /// SHA-256 of the DER certificate, as upper-case hex pairs joined by `:`.
    pub fingerprint: String,
}

/// Why the engine rejected a certificate.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub enum CertificateProblem {
    /// Not signed by a known authority (self-signed or a private CA).
    UnknownAuthority,
    /// Issued for another name.
    OtherName,
    NotYetValid,
    Expired,
    Revoked,
    /// Weak algorithm or key.
    Insecure,
    Other,
}

/// The rejected certificate, shown to the user so they can decide.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CertificateInfo {
    pub host: String,
    pub fingerprint: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issuer: Option<String>,
    /// ISO 8601 end of validity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
    pub problems: Vec<CertificateProblem>,
    /// The service trusts another certificate for this host: the server
    /// changed it (renewal) or someone is intercepting the connection.
    pub changed: bool,
}

impl CertificateInfo {
    /// A revoked certificate is never trusted.
    pub fn can_be_trusted(&self) -> bool {
        !self.problems.contains(&CertificateProblem::Revoked)
    }
}

/// SHA-256 fingerprint of a DER certificate, as shown by browsers and by
/// `openssl x509 -fingerprint -sha256`.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn fingerprint(der: &[u8]) -> String {
    Sha256::digest(der)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Host of a URL as certificates name it (IPv6 without brackets).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn host_of(url: &url::Url) -> Option<String> {
    Some(match url.host()? {
        url::Host::Ipv6(address) => address.to_string(),
        host => host.to_string(),
    })
}

/// DER bytes of the first certificate in a PEM text.
#[cfg_attr(not(any(test, target_os = "windows")), allow(dead_code))]
pub fn pem_to_der(pem: &str) -> Option<Vec<u8>> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let body = pem
        .split("-----BEGIN CERTIFICATE-----")
        .nth(1)?
        .split("-----END CERTIFICATE-----")
        .next()?;
    let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    STANDARD.decode(compact).ok().filter(|der| !der.is_empty())
}

/// What a DER certificate says about itself, read without the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
pub struct CertificateSummary {
    /// Distinguished names, most specific part first (`CN=…, O=…, C=…`).
    pub subject: Option<String>,
    pub issuer: Option<String>,
    /// Validity, in seconds since 1970.
    pub not_before: Option<i64>,
    pub not_after: Option<i64>,
}

/// Reads the subject, issuer and validity of a DER (X.509) certificate.
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
pub fn summarize(der: &[u8]) -> Option<CertificateSummary> {
    let (_, certificate, _) = der::read(der, der::SEQUENCE)?;
    let (_, mut tbs, _) = der::read(certificate, der::SEQUENCE)?;
    // [0] version, absent in version 1 certificates.
    if tbs.first() == Some(&0xa0) {
        tbs = der::next(tbs)?.2;
    }
    let (_, _serial, rest) = der::next(tbs)?;
    let (_, _algorithm, rest) = der::next(rest)?;
    let (_, issuer, rest) = der::read(rest, der::SEQUENCE)?;
    let (_, validity, rest) = der::read(rest, der::SEQUENCE)?;
    let (_, subject, _) = der::read(rest, der::SEQUENCE)?;
    let (before_tag, before, rest) = der::next(validity)?;
    let (after_tag, after, _) = der::next(rest)?;
    Some(CertificateSummary {
        subject: der::name(subject),
        issuer: der::name(issuer),
        not_before: der::time(before_tag, before),
        not_after: der::time(after_tag, after),
    })
}

/// Just enough DER to read the names and dates of a certificate.
mod der {
    pub const SEQUENCE: u8 = 0x30;
    const SET: u8 = 0x31;
    const OID: u8 = 0x06;
    const UTC_TIME: u8 = 0x17;
    const GENERALIZED_TIME: u8 = 0x18;

    /// The next element: its tag, its contents and what follows it.
    pub fn next(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
        let (&tag, rest) = input.split_first()?;
        let (&first, rest) = rest.split_first()?;
        let (length, rest) = if first < 0x80 {
            (usize::from(first), rest)
        } else {
            let bytes = usize::from(first & 0x7f);
            if bytes == 0 || bytes > 4 || rest.len() < bytes {
                return None;
            }
            let length = rest[..bytes]
                .iter()
                .fold(0usize, |length, &b| (length << 8) | usize::from(b));
            (length, &rest[bytes..])
        };
        (rest.len() >= length).then(|| (tag, &rest[..length], &rest[length..]))
    }

    /// The next element, which must have tag `tag`.
    pub fn read(input: &[u8], tag: u8) -> Option<(u8, &[u8], &[u8])> {
        next(input).filter(|(found, _, _)| *found == tag)
    }

    /// A Name as `CN=…, O=…`, most specific part first (RFC 4514 order).
    pub fn name(mut sets: &[u8]) -> Option<String> {
        let mut parts = Vec::new();
        while !sets.is_empty() {
            let (_, set, rest) = read(sets, SET)?;
            sets = rest;
            let mut attributes = set;
            while !attributes.is_empty() {
                let (_, attribute, rest) = read(attributes, SEQUENCE)?;
                attributes = rest;
                let (_, oid, value) = read(attribute, OID)?;
                let (tag, value, _) = next(value)?;
                if let (Some(label), Some(value)) = (label(oid), text(tag, value)) {
                    parts.push(format!("{label}={value}"));
                }
            }
        }
        parts.reverse();
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    fn label(oid: &[u8]) -> Option<&'static str> {
        Some(match oid {
            [0x55, 0x04, 0x03] => "CN",
            [0x55, 0x04, 0x06] => "C",
            [0x55, 0x04, 0x07] => "L",
            [0x55, 0x04, 0x08] => "ST",
            [0x55, 0x04, 0x0a] => "O",
            [0x55, 0x04, 0x0b] => "OU",
            [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x01] => "E",
            _ => return None,
        })
    }

    fn text(tag: u8, value: &[u8]) -> Option<String> {
        match tag {
            // UTF8String, PrintableString, IA5String
            0x0c | 0x13 | 0x16 => String::from_utf8(value.to_vec()).ok(),
            // TeletexString, taken as Latin-1
            0x14 => Some(value.iter().map(|&b| char::from(b)).collect()),
            // BMPString
            0x1e => {
                let units: Vec<u16> = value
                    .chunks_exact(2)
                    .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                    .collect();
                String::from_utf16(&units).ok()
            }
            _ => None,
        }
    }

    /// UTCTime (`YYMMDDHHMMSSZ`) or GeneralizedTime (`YYYYMMDDHHMMSSZ`),
    /// in seconds since 1970.
    pub fn time(tag: u8, value: &[u8]) -> Option<i64> {
        let text = std::str::from_utf8(value).ok()?.strip_suffix('Z')?;
        let (year, rest) = match tag {
            UTC_TIME => {
                let year: i64 = text.get(..2)?.parse().ok()?;
                (
                    if year < 50 { 2000 + year } else { 1900 + year },
                    &text[2..],
                )
            }
            GENERALIZED_TIME => (text.get(..4)?.parse().ok()?, &text[4..]),
            _ => return None,
        };
        if rest.len() != 10 || !rest.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let field = |i: usize| rest[i..i + 2].parse::<i64>().ok();
        let (month, day) = (field(0)?, field(2)?);
        let (hour, minute, second) = (field(4)?, field(6)?, field(8)?);
        Some(days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second)
    }

    /// Days since 1970-01-01 of a date of the proleptic Gregorian calendar.
    fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
        let year = if month <= 2 { year - 1 } else { year };
        let era = year.div_euclid(400);
        let year_of_era = year - era * 400;
        let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }
}

/// ISO 8601 date (UTC) of a time in seconds since 1970; `None` if unset.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn iso_date(seconds: f64) -> Option<String> {
    if !seconds.is_finite() || seconds <= 0.0 {
        return None;
    }
    let seconds = seconds as i64;
    let (y, m, d) = crate::backup::civil_from_days(seconds.div_euclid(86_400));
    let s = seconds.rem_euclid(86_400);
    Some(format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        s / 3600,
        s % 3600 / 60,
        s % 60
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `openssl req -x509 -subj "/C=ES/O=Test Org/CN=grafana.lan"`, valid
    /// from 2024-01-02 03:04:05 (UTCTime) to 2050-06-07 08:09:10
    /// (GeneralizedTime).
    const TEST_CERTIFICATE: &str = "MIIBwzCCAWmgAwIBAgIUcgPCK2bCQ4APiQd9mkzR8yhbX+kwCgYIKoZIzj0EAwIwNjELMAkGA1UEBhMCRVMxETAPBgNVBAoMCFRlc3QgT3JnMRQwEgYDVQQDDAtncmFmYW5hLmxhbjAgFw0yNDAxMDIwMzA0MDVaGA8yMDUwMDYwNzA4MDkxMFowNjELMAkGA1UEBhMCRVMxETAPBgNVBAoMCFRlc3QgT3JnMRQwEgYDVQQDDAtncmFmYW5hLmxhbjBZMBMGByqGSM49AgEGCCqGSM49AwEHA0IABBJ++CvvkdwzMk952Ooyl/4mj/nxCquS/9HjkFlNyFsYu4oKxw6RW9jJDzlxf780Zc5tdHMFCMM5g0wJLkPWaR2jUzBRMB0GA1UdDgQWBBQqC4xXuebJ9r0tMAGFKjOcdHq3uDAfBgNVHSMEGDAWgBQqC4xXuebJ9r0tMAGFKjOcdHq3uDAPBgNVHRMBAf8EBTADAQH/MAoGCCqGSM49BAMCA0gAMEUCIGcKN8B6xUF4ma41/wPmm6LAni2ZBugp6rcfLbbVWN2QAiEAgMKBCBWEv6i/sNBrtDtrC3cXqjnf6JWtu6yON8QC09k=";

    #[test]
    fn reads_a_certificate() {
        use base64::Engine;
        let der = base64::engine::general_purpose::STANDARD
            .decode(TEST_CERTIFICATE)
            .unwrap();
        let summary = summarize(&der).unwrap();
        assert_eq!(
            summary.subject.as_deref(),
            Some("CN=grafana.lan, O=Test Org, C=ES")
        );
        assert_eq!(summary.issuer, summary.subject);
        assert_eq!(
            summary
                .not_before
                .and_then(|s| iso_date(s as f64))
                .as_deref(),
            Some("2024-01-02T03:04:05Z")
        );
        assert_eq!(
            summary
                .not_after
                .and_then(|s| iso_date(s as f64))
                .as_deref(),
            Some("2050-06-07T08:09:10Z")
        );
        assert_eq!(
            fingerprint(&der),
            "75:1A:22:2C:F8:59:5F:7F:D1:12:33:32:92:97:25:1A:E4:A5:62:61:45:76:3C:9C:13:50:0D:02:D8:06:2E:CB"
        );
        assert_eq!(summarize(&der[..der.len() / 2]), None);
        assert_eq!(summarize(b"not a certificate"), None);
    }

    #[test]
    fn formats_sha256_fingerprints() {
        // sha256("abc")
        assert_eq!(
            fingerprint(b"abc"),
            "BA:78:16:BF:8F:01:CF:EA:41:41:40:DE:5D:AE:22:23:B0:03:61:A3:96:17:7A:9C:B4:10:FF:61:F2:00:15:AD"
        );
    }

    #[test]
    fn revoked_certificates_cannot_be_trusted() {
        let mut info = CertificateInfo {
            host: "grafana.lan".into(),
            fingerprint: fingerprint(b"x"),
            subject: None,
            issuer: None,
            expires: None,
            problems: vec![CertificateProblem::UnknownAuthority],
            changed: false,
        };
        assert!(info.can_be_trusted());
        info.problems.push(CertificateProblem::Revoked);
        assert!(!info.can_be_trusted());
    }

    #[test]
    fn serializes_for_the_ui() {
        let info = CertificateInfo {
            host: "h".into(),
            fingerprint: "AA".into(),
            subject: Some("CN=h".into()),
            issuer: None,
            expires: None,
            problems: vec![
                CertificateProblem::UnknownAuthority,
                CertificateProblem::OtherName,
            ],
            changed: true,
        };
        assert_eq!(
            serde_json::to_value(info).unwrap(),
            serde_json::json!({
                "host": "h", "fingerprint": "AA", "subject": "CN=h",
                "problems": ["unknownAuthority", "otherName"], "changed": true
            })
        );
    }

    #[test]
    fn reads_certificates_from_pem() {
        let pem = "-----BEGIN CERTIFICATE-----\r\nYWJj\r\n-----END CERTIFICATE-----\r\n";
        assert_eq!(pem_to_der(pem).as_deref(), Some(&b"abc"[..]));
        assert_eq!(pem_to_der("not a certificate"), None);
        assert_eq!(
            host_of(&url::Url::parse("https://[::1]:8443/").unwrap()).as_deref(),
            Some("::1")
        );
    }

    #[test]
    fn formats_expiry_dates() {
        assert_eq!(iso_date(0.0), None);
        assert_eq!(
            iso_date(1_796_601_600.5).as_deref(),
            Some("2026-12-07T00:00:00Z")
        );
        assert_eq!(
            iso_date(951_782_399.0).as_deref(),
            Some("2000-02-28T23:59:59Z")
        );
    }
}
