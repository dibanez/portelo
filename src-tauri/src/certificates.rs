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

/// ISO 8601 date (UTC) of a time in seconds since 1970; `None` if unset.
#[cfg_attr(not(any(test, target_os = "windows")), allow(dead_code))]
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
