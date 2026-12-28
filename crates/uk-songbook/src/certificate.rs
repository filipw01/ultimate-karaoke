//! The certificate the program makes for itself: nobody vouches for it, so every browser asks once. The one place that
//! another way (a name with a real certificate) would take.

use std::error::Error;
use std::fs;
use std::io::Write;
use std::net::IpAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use rcgen::{CertificateParams, DnType, ExtendedKeyUsagePurpose, KeyPair, KeyUsagePurpose};
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer};

/// Apple takes no server certificate that is valid for more than 825 days, public ones 398.
const VALID: Duration = Duration::from_secs(397 * 86_400);
/// A new one is made when the old one has less than this left.
const LEFT: Duration = Duration::from_secs(30 * 86_400);

/// The one in `folder` if it is for this address and still good, else a new one, kept there. The same one evening after
/// evening matters: a browser that remembers a warning remembers it for one certificate.
pub(crate) fn server_config(folder: &Path, address: IpAddr) -> Result<Arc<ServerConfig>, Box<dyn Error + Send + Sync>> {
    // One for each address: a computer that has another network now keeps the one a phone has accepted at home.
    let file = folder.join(format!("{}.pem", address.to_string().replace(':', "-")));
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?;
    let kept = fs::read_to_string(&file).ok().filter(|text| is_good(text, address, now));
    let text = match kept {
        Some(text) => text,
        None => {
            let text = make(address, now)?;
            fs::create_dir_all(folder)?;
            keep(&file, &text)?;
            text
        }
    };

    let cert = CertificateDer::from_pem_slice(text.as_bytes())?;
    let key = PrivateKeyDer::from_pem_slice(text.as_bytes())?;
    #[expect(deprecated, reason = "`ring`, as the rest of the app: the other provider needs cmake")]
    let provider = tokio_rustls::rustls::crypto::ring::default_provider();
    let mut config = ServerConfig::builder_with_provider(provider.into())
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)?;
    // No HTTP/2: a WebSocket needs an extension there.
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

/// The first line, before the certificate, says for what and until when it is.
fn is_good(text: &str, address: IpAddr, now: Duration) -> bool {
    let mut words = text.lines().next().unwrap_or_default().split(' ');
    let is_for_it = words.next() == Some(&address.to_string());
    let until = words.next().and_then(|until| until.parse().ok()).map(Duration::from_secs);
    is_for_it && until.is_some_and(|until| now + LEFT < until)
}

/// Certificate and key in one text, so that one never belongs to another.
fn make(address: IpAddr, now: Duration) -> Result<String, Box<dyn Error + Send + Sync>> {
    let key = KeyPair::generate()?;
    let mut params = CertificateParams::new(vec![address.to_string()])?;
    params.distinguished_name.push(DnType::CommonName, "Ultimate Karaoke on this computer");
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    // A day back: a phone's clock may be behind.
    params.not_before = (SystemTime::now() - Duration::from_secs(86_400)).into();
    params.not_after = (SystemTime::now() + VALID).into();
    let cert = params.self_signed(&key)?;
    Ok(format!("{address} {}\n{}{}", (now + VALID).as_secs(), cert.pem(), key.serialize_pem()))
}

/// Readable by its owner only from the first byte on, and there as a whole or not at all.
fn keep(file: &Path, text: &str) -> std::io::Result<()> {
    let new = file.with_extension(format!("{}.new", std::process::id()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(&new)?.write_all(text.as_bytes())?;
    fs::rename(new, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_address_keeps_its_own_certificate_readable_by_its_owner_only() {
        let folder = tempfile::tempdir().unwrap();
        let make = |address: &str| {
            server_config(folder.path(), address.parse().unwrap()).unwrap();
            fs::read_to_string(folder.path().join(format!("{address}.pem"))).unwrap()
        };
        let (first, other) = (make("127.0.0.1"), make("192.0.2.7"));
        assert_ne!(first, other);
        assert_eq!((make("127.0.0.1"), make("192.0.2.7")), (first, other));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let kept = fs::metadata(folder.path().join("127.0.0.1.pem")).unwrap();
            assert_eq!(kept.permissions().mode() & 0o777, 0o600);
        }
    }
}
