mod authorization;

use ucs_protocol::personal::{
    PersonalErrorCode, PersonalRequest, PersonalResponse, PersonalResult,
};

use crate::security::{AccessControl, ClientRole};

pub fn dispatch(
    access: &AccessControl,
    role: ClientRole,
    request: PersonalRequest,
) -> Box<PersonalResponse> {
    if let Err(response) = authorization::authorize_request(access, role, &request) {
        return response;
    }

    Box::new(PersonalResponse {
        request_id: request.request_id,
        result: PersonalResult::Error {
            code: PersonalErrorCode::UnsupportedOperation,
            message: "Personal operation not implemented".to_owned(),
        },
    })
}
