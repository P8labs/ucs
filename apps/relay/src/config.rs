use std::{env, net::SocketAddr, path::PathBuf};

use anyhow::{Context, Result, bail, ensure};

use ucs_protocol::RelayMode;

use crate::security::{AccessControl, OwnerIdentity};

#[derive(Debug, Clone)]
pub struct RelayConfig {
    pub bind: SocketAddr,
    pub access: AccessControl,

    pub tls_certificate: PathBuf,
    pub tls_private_key: PathBuf,
}

impl RelayConfig {
    pub fn from_env() -> Result<Self> {
        let bind = env::var("UCS_BIND")
            .unwrap_or_else(|_| "127.0.0.1:7443".into())
            .parse::<SocketAddr>()
            .context("Invalid UCS_BIND address")?;

        let mode = match env::var("UCS_MODE") {
            Ok(mode) => mode,

            Err(env::VarError::NotPresent) => "public".into(),

            Err(error) => return Err(error.into()),
        };

        let access = match mode.as_str() {
            "public" => AccessControl::public(),

            "personal" => {
                let address =
                    env::var("UCS_OWNER_ADDRESS").context("UCS_OWNER_ADDRESS is required")?;

                let public_key =
                    env::var("UCS_OWNER_PUBLIC_KEY").context("UCS_OWNER_PUBLIC_KEY is required")?;

                let owner = OwnerIdentity::new(address, &public_key)?;

                AccessControl::personal(owner)
            }

            _ => bail!("Invalid UCS_MODE"),
        };

        ensure!(
            bind.ip().is_loopback(),
            "UCS currently requires a loopback listening address"
        );

        let tls_certificate =
            PathBuf::from(env::var("UCS_TLS_CERT").context("UCS_TLS_CERT is required")?);

        let tls_private_key =
            PathBuf::from(env::var("UCS_TLS_KEY").context("UCS_TLS_KEY is required")?);

        ensure!(
            tls_certificate.is_file(),
            "TLS certificate file does not exist"
        );

        ensure!(
            tls_private_key.is_file(),
            "TLS private key file does not exist"
        );

        Ok(Self {
            bind,
            access,
            tls_certificate,
            tls_private_key,
        })
    }
}
