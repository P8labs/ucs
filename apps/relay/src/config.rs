use std::{env, net::SocketAddr};

use anyhow::{Context, Result, bail, ensure};

use ucs_protocol::RelayMode;

use crate::security::{AccessControl, OwnerIdentity};

#[derive(Debug, Clone)]
pub struct RelayConfig {
    pub bind: SocketAddr,
    pub access: AccessControl,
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

        Ok(Self { bind, access })
    }
}
