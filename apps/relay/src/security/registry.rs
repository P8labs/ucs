use ucs_storage::{IdentityRegistry, RegistrationOutcome};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityRejection {
    KeyMismatch,
    StorageUnavailable,
}

impl IdentityRejection {
    pub fn code(self) -> u16 {
        match self {
            Self::KeyMismatch => 403,
            Self::StorageUnavailable => 503,
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::KeyMismatch => "Identity public key mismatch",

            Self::StorageUnavailable => "Identity verification unavailable",
        }
    }
}

pub async fn enforce_identity(
    registry: &IdentityRegistry,
    address: &str,
    public_key: &[u8; 32],
) -> Result<(), IdentityRejection> {
    match registry.register_or_verify(address, public_key).await {
        Ok(RegistrationOutcome::Registered) => {
            tracing::info!(
                address = %address,
                "New identity registered"
            );

            Ok(())
        }

        Ok(RegistrationOutcome::Verified) => {
            tracing::debug!(
                address = %address,
                "Persistent identity verified"
            );

            Ok(())
        }

        Ok(RegistrationOutcome::KeyMismatch) => {
            tracing::warn!(
                address = %address,
                "Identity public key mismatch"
            );

            Err(IdentityRejection::KeyMismatch)
        }

        Err(error) => {
            tracing::error!(
                address = %address,
                error = %error,
                "Persistent identity verification failed"
            );

            Err(IdentityRejection::StorageUnavailable)
        }
    }
}
