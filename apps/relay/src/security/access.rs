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
        match &self.owner {
            Some(owner) if owner.matches(address, public_key) => ClientRole::Owner,

            _ => ClientRole::Native,
        }
    }

    pub fn authorize_personal(&self, role: ClientRole) -> Result<(), PersonalErrorCode> {
        if self.mode != RelayMode::Personal {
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

use ucs_protocol::personal::{PersonalRequest, PersonalResponse, PersonalResult};

impl AccessControl {
    pub fn check_personal_request(
        &self,
        role: ClientRole,
        request: &PersonalRequest,
    ) -> Option<PersonalResponse> {
        if let Err(code) = self.authorize_personal(role) {
            return Some(PersonalResponse::error(
                request.request_id,
                code,
                "Personal access denied",
            ));
        }

        if request.request_id.is_nil() {
            return Some(PersonalResponse::error(
                request.request_id,
                PersonalErrorCode::InvalidArgument,
                "Invalid request ID",
            ));
        }

        None
    }

    pub fn handle_development_request(
        &self,
        role: ClientRole,
        request: PersonalRequest,
    ) -> PersonalResponse {
        if let Some(response) = self.check_personal_request(role, &request) {
            return response;
        }

        PersonalResponse::new(
            request.request_id,
            PersonalResult::Error {
                code: PersonalErrorCode::UnsupportedOperation,

                message: "Personal service is not implemented yet".into(),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use ed25519_dalek::SigningKey;

    use ucs_protocol::personal::{PersonalOperation, PersonalResult};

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

    #[test]
    fn rejects_nil_request_id() {
        let request = PersonalRequest {
            request_id: uuid::Uuid::nil(),

            operation: PersonalOperation::ListPlugins,
        };

        let response = personal().handle_development_request(ClientRole::Owner, request);

        assert!(matches!(
            response.result,
            PersonalResult::Error {
                code: PersonalErrorCode::InvalidArgument,
                ..
            }
        ));
    }

    #[test]
    fn preserves_request_correlation() {
        let request = PersonalRequest::new(PersonalOperation::ListPlugins);

        let id = request.request_id;

        let response = personal().handle_development_request(ClientRole::Native, request);

        assert_eq!(response.request_id, id,);

        assert!(matches!(
            response.result,
            PersonalResult::Error {
                code: PersonalErrorCode::Unauthorized,
                ..
            }
        ));
    }
}
