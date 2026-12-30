//! Signs the iOS/macOS CalDAV configuration profiles (`caldav_access::build_mobileconfig`) as CMS
//! SignedData with the profile embedded, so the device shows them as "Verified" instead of
//! "Not Verified". The certificate is the API host's TLS certificate, which the
//! `profile-signing` service in `docker-compose.prod.yml` exports from Traefik's acme.json and
//! replaces on renewal: the files are re-read whenever their size or mtime changes.
//!
//! Signing is optional. Any failure (files missing, key not matching, certificate expired) is
//! logged and the profile goes out unsigned, which iOS still installs.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use openssl::asn1::Asn1Time;
use openssl::nid::Nid;
use openssl::pkcs7::{Pkcs7, Pkcs7Flags};
use openssl::pkey::{PKey, Private};
use openssl::stack::Stack;
use openssl::x509::X509;

/// Size and mtime of one file; a change in either means "reload".
type FileStamp = (u64, Option<SystemTime>);

fn file_stamp(path: &Path) -> Result<FileStamp, String> {
    let meta = fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((meta.len(), meta.modified().ok()))
}

struct Loaded {
    stamp: (FileStamp, FileStamp),
    cert: X509,
    /// Intermediates that follow the leaf in the certificate file.
    chain: Vec<X509>,
    key: PKey<Private>,
}

pub struct ProfileSigner {
    cert_path: PathBuf,
    key_path: PathBuf,
    loaded: Mutex<Option<Arc<Loaded>>>,
}

impl ProfileSigner {
    pub fn new(cert_path: impl Into<PathBuf>, key_path: impl Into<PathBuf>) -> Self {
        Self {
            cert_path: cert_path.into(),
            key_path: key_path.into(),
            loaded: Mutex::new(None),
        }
    }

    /// Blocking (reads files). The signed profile in DER, for `application/x-apple-aspen-config`.
    pub fn sign(&self, profile: &[u8]) -> Result<Vec<u8>, String> {
        let loaded = self.current()?;
        let mut chain = Stack::new().map_err(|e| e.to_string())?;
        for cert in &loaded.chain {
            chain.push(cert.clone()).map_err(|e| e.to_string())?;
        }
        // BINARY: sign the bytes as they are, no S/MIME text canonicalisation.
        Pkcs7::sign(
            &loaded.cert,
            &loaded.key,
            &chain,
            profile,
            Pkcs7Flags::BINARY,
        )
        .and_then(|signed| signed.to_der())
        .map_err(|e| format!("signing failed: {e}"))
    }

    /// Blocking. Subject and expiry of the certificate in use, for the startup log.
    pub fn describe(&self) -> Result<String, String> {
        let loaded = self.current()?;
        let subject = loaded
            .cert
            .subject_name()
            .entries_by_nid(Nid::COMMONNAME)
            .next()
            .and_then(|e| e.data().as_utf8().ok())
            .map(|cn| cn.to_string())
            .unwrap_or_else(|| "(no CN)".into());
        Ok(format!(
            "CN={subject}, valid until {}",
            loaded.cert.not_after()
        ))
    }

    fn current(&self) -> Result<Arc<Loaded>, String> {
        let stamp = (file_stamp(&self.cert_path)?, file_stamp(&self.key_path)?);
        if let Some(loaded) = lock(&self.loaded).as_ref().filter(|l| l.stamp == stamp) {
            return Ok(loaded.clone());
        }
        let loaded = Arc::new(load(&self.cert_path, &self.key_path, stamp)?);
        *lock(&self.loaded) = Some(loaded.clone());
        Ok(loaded)
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn load(
    cert_path: &Path,
    key_path: &Path,
    stamp: (FileStamp, FileStamp),
) -> Result<Loaded, String> {
    let pem = fs::read(cert_path).map_err(|e| format!("{}: {e}", cert_path.display()))?;
    let mut certs = X509::stack_from_pem(&pem)
        .map_err(|e| format!("{}: not a PEM certificate: {e}", cert_path.display()))?;
    if certs.is_empty() {
        return Err(format!("{}: no certificate in file", cert_path.display()));
    }
    let cert = certs.remove(0);
    let key_pem = fs::read(key_path).map_err(|e| format!("{}: {e}", key_path.display()))?;
    let key = PKey::private_key_from_pem(&key_pem)
        .map_err(|e| format!("{}: not a PEM private key: {e}", key_path.display()))?;

    let matches = cert
        .public_key()
        .map(|public| public.public_eq(&key))
        .unwrap_or(false);
    if !matches {
        return Err("private key does not belong to the certificate".into());
    }
    let now = Asn1Time::days_from_now(0).map_err(|e| e.to_string())?;
    if cert.not_after() < now {
        return Err(format!("certificate expired on {}", cert.not_after()));
    }
    Ok(Loaded {
        stamp,
        cert,
        chain: certs,
        key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use openssl::bn::BigNum;
    use openssl::ec::{EcGroup, EcKey};
    use openssl::hash::MessageDigest;
    use openssl::pkcs7::Pkcs7;
    use openssl::x509::extension::BasicConstraints;
    use openssl::x509::store::X509StoreBuilder;
    use openssl::x509::{X509Builder, X509NameBuilder};

    fn key() -> PKey<Private> {
        let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).unwrap();
        PKey::from_ec_key(EcKey::generate(&group).unwrap()).unwrap()
    }

    /// A certificate for `cn` signed by `issuer` (self-signed when `None`).
    fn cert(
        cn: &str,
        key: &PKey<Private>,
        issuer: Option<(&X509, &PKey<Private>)>,
        days: u32,
    ) -> X509 {
        let mut name = X509NameBuilder::new().unwrap();
        name.append_entry_by_nid(Nid::COMMONNAME, cn).unwrap();
        let name = name.build();
        let mut b = X509Builder::new().unwrap();
        b.set_version(2).unwrap();
        b.set_serial_number(&BigNum::from_u32(1).unwrap().to_asn1_integer().unwrap())
            .unwrap();
        b.set_subject_name(&name).unwrap();
        b.set_issuer_name(issuer.map_or(&name, |(c, _)| c.subject_name()))
            .unwrap();
        b.set_pubkey(key).unwrap();
        if issuer.is_none() {
            b.append_extension(BasicConstraints::new().critical().ca().build().unwrap())
                .unwrap();
        }
        b.set_not_before(&Asn1Time::days_from_now(0).unwrap())
            .unwrap();
        b.set_not_after(&Asn1Time::days_from_now(days).unwrap())
            .unwrap();
        b.sign(issuer.map_or(key, |(_, k)| k), MessageDigest::sha256())
            .unwrap();
        b.build()
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "oscar-profile-signing-{name}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_pair(dir: &Path, certs: &[&X509], key: &PKey<Private>) -> (PathBuf, PathBuf) {
        let cert_path = dir.join("certificate.pem");
        let key_path = dir.join("privatekey.pem");
        let pem: Vec<u8> = certs.iter().flat_map(|c| c.to_pem().unwrap()).collect();
        fs::write(&cert_path, pem).unwrap();
        fs::write(&key_path, key.private_key_to_pem_pkcs8().unwrap()).unwrap();
        (cert_path, key_path)
    }

    #[test]
    fn signs_with_embedded_content_and_chain_that_verifies_against_the_root() {
        let root_key = key();
        let root = cert("Test Root", &root_key, None, 30);
        let leaf_key = key();
        let leaf = cert("api.oscar.test", &leaf_key, Some((&root, &root_key)), 30);
        let dir = temp_dir("ok");
        let (cert_path, key_path) = write_pair(&dir, &[&leaf, &root], &leaf_key);

        let signer = ProfileSigner::new(&cert_path, &key_path);
        let profile = b"<?xml version=\"1.0\"?>\r\n<plist>\n</plist>\n";
        let der = signer.sign(profile).unwrap();

        let signed = Pkcs7::from_der(&der).unwrap();
        let mut store = X509StoreBuilder::new().unwrap();
        store.add_cert(root.clone()).unwrap();
        let store = store.build();
        let mut content = Vec::new();
        signed
            .verify(
                &Stack::new().unwrap(),
                &store,
                None,
                Some(&mut content),
                Pkcs7Flags::BINARY,
            )
            .unwrap();
        assert_eq!(content, profile, "content must be embedded byte for byte");
        assert!(signer.describe().unwrap().starts_with("CN=api.oscar.test"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejects_a_key_from_another_certificate_and_missing_files() {
        let cert_key = key();
        let leaf = cert("api.oscar.test", &cert_key, None, 30);
        let dir = temp_dir("mismatch");
        let (cert_path, key_path) = write_pair(&dir, &[&leaf], &key());
        let err = ProfileSigner::new(&cert_path, &key_path)
            .sign(b"x")
            .unwrap_err();
        assert!(err.contains("does not belong"), "{err}");

        let missing = ProfileSigner::new(dir.join("nope.pem"), &key_path);
        assert!(missing.sign(b"x").is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn picks_up_a_renewed_certificate() {
        let old_key = key();
        let old = cert("old.oscar.test", &old_key, None, 30);
        let dir = temp_dir("renew");
        let (cert_path, key_path) = write_pair(&dir, &[&old], &old_key);
        let signer = ProfileSigner::new(&cert_path, &key_path);
        assert!(signer.describe().unwrap().starts_with("CN=old.oscar.test"));

        // A renewal writes a new pair; the size changes even within the same mtime second.
        let new_key = key();
        let new = cert("renewed-host.oscar.test", &new_key, None, 30);
        write_pair(&dir, &[&new], &new_key);
        assert!(signer
            .describe()
            .unwrap()
            .starts_with("CN=renewed-host.oscar.test"));
        assert!(signer.sign(b"x").is_ok());
        fs::remove_dir_all(dir).unwrap();
    }
}
