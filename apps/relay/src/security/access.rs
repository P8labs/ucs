use ucs_protocol::{RelayMode, personal::PersonalErrorCode};

use super::owner::OwnerIdentity;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientRole {
    Native,
    Owner,
}

#[derive(Debug, Clone)]
pub struct AccessControl {
    mode: RelayMode,
    owner: Option<OwnerIdentity>,
}

impl AccessControl {
    pub fn public() -> Self {
        Self {
            mode: RelayMode::Public,
            owner: None,
        }
    }

    pub fn personal(owner: OwnerIdentity) -> Self {
        Self {
            mode: RelayMode::Personal,
            owner: Some(owner),
        }
    }

    pub fn mode(&self) -> RelayMode {
        self.mode
    }

    pub fn classify(&self, address: &str, public_key: &[u8; 32]) -> ClientRole {
        if self.mode() == RelayMode::Personal
            && let Some(owner) = &self.owner
            && owner.matches(address, public_key)
        {
            return ClientRole::Owner;
        }

        ClientRole::Native
    }

    pub fn authorize_personal(&self, role: ClientRole) -> Result<(), PersonalErrorCode> {
        if self.mode() != RelayMode::Personal {
            return Err(PersonalErrorCode::PersonalModeRequired);
        }

        if role != ClientRole::Owner {
            return Err(PersonalErrorCode::Unauthorized);
        }

        Ok(())
    }

    pub fn permits_identity(&self, address: &str, public_key: &[u8; 32]) -> bool {
        match &self.owner {
            Some(owner) if owner.address() == address => owner.matches(address, public_key),

            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use ed25519_dalek::SigningKey;

    fn public_key(seed: u8) -> [u8; 32] {
        SigningKey::from_bytes(&[seed; 32])
            .verifying_key()
            .to_bytes()
    }

    fn owner() -> OwnerIdentity {
        OwnerIdentity::new("priyanshu.com".into(), &hex::encode(public_key(1))).unwrap()
    }

    fn personal() -> AccessControl {
        AccessControl::personal(owner())
    }

    #[test]
    fn recognizes_owner() {
        assert_eq!(
            personal().classify("priyanshu.com", &public_key(1),),
            ClientRole::Owner,
        );
    }

    #[test]
    fn rejects_wrong_owner_key() {
        assert_eq!(
            personal().classify("priyanshu.com", &public_key(2),),
            ClientRole::Native,
        );
    }

    #[test]
    fn rejects_wrong_owner_address() {
        assert_eq!(
            personal().classify("alice", &public_key(1),),
            ClientRole::Native,
        );
    }

    #[test]
    fn public_mode_has_no_owner() {
        assert_eq!(
            AccessControl::public().classify("priyanshu.com", &public_key(1),),
            ClientRole::Native,
        );
    }

    #[test]
    fn permits_owner_personal_access() {
        assert!(personal().authorize_personal(ClientRole::Owner,).is_ok());
    }

    #[test]
    fn denies_non_owner_personal_access() {
        assert_eq!(
            personal().authorize_personal(ClientRole::Native,),
            Err(PersonalErrorCode::Unauthorized),
        );
    }

    #[test]
    fn denies_personal_access_in_public_mode() {
        assert_eq!(
            AccessControl::public().authorize_personal(ClientRole::Owner,),
            Err(PersonalErrorCode::PersonalModeRequired),
        );
    }

    #[test]
    fn reserves_owner_address() {
        assert!(!personal().permits_identity("priyanshu.com", &public_key(2),));
    }

    #[test]
    fn permits_correct_owner_identity() {
        assert!(personal().permits_identity("priyanshu.com", &public_key(1),));
    }

    #[test]
    fn permits_other_native_identities() {
        assert!(personal().permits_identity("alice", &public_key(2),));
    }
}

#[cfg(test)]
mod role_tests {
    use super::*;

    use ucs_crypto::Identity;

    #[test]
    fn public_client_is_native() {
        let identity = Identity::generate();
        let access = AccessControl::public();

        assert_eq!(
            access.classify("alice.com", &identity.public_key(),),
            ClientRole::Native,
        );
    }

    #[test]
    fn owner_requires_matching_address_and_key() {
        let alice = Identity::generate();
        let bob = Identity::generate();

        let owner =
            OwnerIdentity::new("alice.com".to_string(), &hex::encode(alice.public_key())).unwrap();

        let access = AccessControl::personal(owner);

        assert_eq!(
            access.classify("alice.com", &alice.public_key(),),
            ClientRole::Owner,
        );

        assert_eq!(
            access.classify("bob.com", &bob.public_key(),),
            ClientRole::Native,
        );

        assert_eq!(
            access.classify("alice.com", &bob.public_key(),),
            ClientRole::Native,
        );

        assert_eq!(
            access.classify("bob.com", &alice.public_key(),),
            ClientRole::Native,
        );
    }
}
