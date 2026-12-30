use std::{path::Path, sync::Arc};

use rustls::{ClientConfig, RootCertStore, crypto::aws_lc_rs, version::TLS13};

use tokio_rustls::TlsConnector;

use crate::TransportResult;

use super::pem::load_certificates;

pub fn client_config(ca_certificate_path: impl AsRef<Path>) -> TransportResult<Arc<ClientConfig>> {
    let certificates = load_certificates(ca_certificate_path)?;

    let mut roots = RootCertStore::empty();

    for certificate in certificates {
        roots.add(certificate)?;
    }

    let mut provider = aws_lc_rs::default_provider();

    provider.kx_groups = vec![aws_lc_rs::kx_group::X25519MLKEM768];

    let provider = Arc::new(provider);

    let mut config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&TLS13])?
        .with_root_certificates(roots)
        .with_no_client_auth();

    config.enable_early_data = false;
    config.resumption = rustls::client::Resumption::disabled();

    Ok(Arc::new(config))
}

pub fn client_connector(ca_certificate_path: impl AsRef<Path>) -> TransportResult<TlsConnector> {
    let config = client_config(ca_certificate_path)?;

    Ok(TlsConnector::from(config))
}
