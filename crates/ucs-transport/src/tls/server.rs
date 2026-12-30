use std::{path::Path, sync::Arc};

use rustls::{ServerConfig, crypto::aws_lc_rs, version::TLS13};

use tokio_rustls::TlsAcceptor;

use crate::TransportResult;

use super::pem::{load_certificates, load_private_key};

pub fn server_config(
    certificate_path: impl AsRef<Path>,
    private_key_path: impl AsRef<Path>,
) -> TransportResult<Arc<ServerConfig>> {
    let certificates = load_certificates(certificate_path)?;

    let private_key = load_private_key(private_key_path)?;

    let mut provider = aws_lc_rs::default_provider();

    provider.kx_groups = vec![aws_lc_rs::kx_group::X25519MLKEM768];

    let provider = Arc::new(provider);

    let mut config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&TLS13])?
        .with_no_client_auth()
        .with_single_cert(certificates, private_key)?;

    config.max_early_data_size = 0;
    config.send_tls13_tickets = 0;

    Ok(Arc::new(config))
}

pub fn server_acceptor(
    certificate_path: impl AsRef<Path>,
    private_key_path: impl AsRef<Path>,
) -> TransportResult<TlsAcceptor> {
    let config = server_config(certificate_path, private_key_path)?;

    Ok(TlsAcceptor::from(config))
}
