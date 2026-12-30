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

#[cfg(test)]
mod tests {
    use super::*;

    use ucs_crypto::Identity;
    use ucs_storage::Database;

    #[tokio::test]
    async fn new_identity_is_allowed() {
        let temporary = tempfile::tempdir().unwrap();

        let database = Database::open(temporary.path().join("ucs.db"))
            .await
            .unwrap();

        let registry = IdentityRegistry::new(database.clone());

        let key = Identity::generate().public_key();

        assert!(
            enforce_identity(&registry, "alice.com", &key,)
                .await
                .is_ok()
        );

        database.close().await;
    }

    #[tokio::test]
    async fn conflicting_identity_is_forbidden() {
        let temporary = tempfile::tempdir().unwrap();

        let database = Database::open(temporary.path().join("ucs.db"))
            .await
            .unwrap();

        let registry = IdentityRegistry::new(database.clone());

        let original = Identity::generate().public_key();
        let conflicting = Identity::generate().public_key();

        enforce_identity(&registry, "alice.com", &original)
            .await
            .unwrap();

        let rejection = enforce_identity(&registry, "alice.com", &conflicting)
            .await
            .unwrap_err();

        assert_eq!(rejection, IdentityRejection::KeyMismatch,);

        assert_eq!(rejection.code(), 403);

        assert!(
            enforce_identity(&registry, "alice.com", &original,)
                .await
                .is_ok()
        );

        database.close().await;
    }

    #[tokio::test]
    async fn unavailable_storage_denies_authentication() {
        let temporary = tempfile::tempdir().unwrap();

        let database = Database::open(temporary.path().join("ucs.db"))
            .await
            .unwrap();

        let registry = IdentityRegistry::new(database.clone());

        let key = Identity::generate().public_key();

        enforce_identity(&registry, "alice.com", &key)
            .await
            .unwrap();

        database.close().await;

        let rejection = enforce_identity(&registry, "alice.com", &key)
            .await
            .unwrap_err();

        assert_eq!(rejection, IdentityRejection::StorageUnavailable,);

        assert_eq!(rejection.code(), 503);
    }
}
