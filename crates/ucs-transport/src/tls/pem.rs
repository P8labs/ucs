use std::{fs::File, io::BufReader, path::Path};

use rustls::pki_types::{CertificateDer, PrivateKeyDer};

use crate::{TransportError, TransportResult};

pub fn load_certificates(path: impl AsRef<Path>) -> TransportResult<Vec<CertificateDer<'static>>> {
    let file = File::open(path)?;

    let mut reader = BufReader::new(file);

    let certificates = rustls_pemfile::certs(&mut reader).collect::<Result<Vec<_>, _>>()?;

    if certificates.is_empty() {
        return Err(TransportError::MissingCertificates);
    }

    Ok(certificates)
}

pub fn load_private_key(path: impl AsRef<Path>) -> TransportResult<PrivateKeyDer<'static>> {
    let file = File::open(path)?;

    let mut reader = BufReader::new(file);

    rustls_pemfile::private_key(&mut reader)?.ok_or(TransportError::MissingPrivateKey)
}
