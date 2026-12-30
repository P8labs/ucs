use ucs_protocol::personal::{
    PersonalErrorCode, PersonalRequest, PersonalResponse, PersonalResult,
};

use crate::security::{AccessControl, ClientRole};

pub fn authorize_request(
    access: &AccessControl,
    role: ClientRole,
    request: &PersonalRequest,
) -> Result<(), Box<PersonalResponse>> {
    if let Err(code) = access.authorize_personal(role) {
        return Err(rejection(request, code));
    }

    if request.request_id.is_nil() {
        return Err(rejection(request, PersonalErrorCode::InvalidArgument));
    }

    Ok(())
}

fn rejection(request: &PersonalRequest, code: PersonalErrorCode) -> Box<PersonalResponse> {
    let message = match &code {
        PersonalErrorCode::PersonalModeRequired => {
            "Personal operations require personal relay mode"
        }

        PersonalErrorCode::Unauthorized => "Owner authorization required",

        PersonalErrorCode::InvalidArgument => "Invalid personal request identifier",

        _ => "Personal request rejected",
    };

    Box::new(PersonalResponse {
        request_id: request.request_id,
        result: PersonalResult::Error {
            code,
            message: message.to_owned(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use uuid::Uuid;

    use ucs_crypto::Identity;
    use ucs_protocol::personal::PersonalOperation;

    use crate::security::OwnerIdentity;

    fn personal_access() -> AccessControl {
        let identity = Identity::generate();

        let owner =
            OwnerIdentity::new("alice.com".to_string(), &hex::encode(identity.public_key()))
                .unwrap();

        AccessControl::personal(owner)
    }

    fn request() -> PersonalRequest {
        PersonalRequest {
            request_id: Uuid::new_v4(),
            operation: PersonalOperation::ListPlugins,
        }
    }

    fn assert_rejected(
        response: PersonalResponse,
        expected_id: Uuid,
        expected_code: PersonalErrorCode,
    ) {
        assert_eq!(response.request_id, expected_id,);

        match response.result {
            PersonalResult::Error { code, .. } => {
                assert_eq!(code, expected_code);
            }

            other => {
                panic!("Expected rejection, received {other:?}");
            }
        }
    }

    #[test]
    fn public_native_client_is_rejected() {
        let access = AccessControl::public();
        let request = request();

        let response = authorize_request(&access, ClientRole::Native, &request).unwrap_err();

        assert_rejected(
            *response,
            request.request_id,
            PersonalErrorCode::PersonalModeRequired,
        );
    }

    #[test]
    fn public_owner_role_is_also_rejected() {
        let access = AccessControl::public();
        let request = request();

        let response = authorize_request(&access, ClientRole::Owner, &request).unwrap_err();

        assert_rejected(
            *response,
            request.request_id,
            PersonalErrorCode::PersonalModeRequired,
        );
    }

    #[test]
    fn personal_native_client_is_rejected() {
        let access = personal_access();
        let request = request();

        let response = authorize_request(&access, ClientRole::Native, &request).unwrap_err();

        assert_rejected(
            *response,
            request.request_id,
            PersonalErrorCode::Unauthorized,
        );
    }

    #[test]
    fn personal_owner_is_authorized() {
        let access = personal_access();

        assert!(authorize_request(&access, ClientRole::Owner, &request(),).is_ok());
    }

    #[test]
    fn nil_request_identifier_is_rejected() {
        let access = personal_access();

        let mut request = request();
        request.request_id = Uuid::nil();

        let response = authorize_request(&access, ClientRole::Owner, &request).unwrap_err();

        assert_rejected(*response, Uuid::nil(), PersonalErrorCode::InvalidArgument);
    }

    #[test]
    fn unauthorized_request_is_rejected_first() {
        let access = personal_access();

        let mut request = request();
        request.request_id = Uuid::nil();

        let response = authorize_request(&access, ClientRole::Native, &request).unwrap_err();

        assert_rejected(*response, Uuid::nil(), PersonalErrorCode::Unauthorized);
    }
}
