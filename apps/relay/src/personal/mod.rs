mod authorization;
mod events;
mod subscription;

pub use events::PersonalEventHub;
pub use subscription::PersonalSubscription;

use ucs_protocol::personal::{
    PersonalErrorCode, PersonalOperation, PersonalRequest, PersonalResponse, PersonalResult,
};

use crate::security::{AccessControl, ClientRole};

pub fn dispatch(
    access: &AccessControl,
    role: ClientRole,
    request: PersonalRequest,
    hub: &PersonalEventHub,
    subscription: &mut PersonalSubscription,
) -> PersonalResponse {
    if let Err(response) = authorization::authorize_request(access, role, &request) {
        return *response;
    }

    let result = match request.operation {
        PersonalOperation::SubscribeEvents => {
            subscription.subscribe(hub);

            PersonalResult::Subscribed
        }

        PersonalOperation::UnsubscribeEvents => {
            subscription.unsubscribe();

            PersonalResult::Unsubscribed
        }

        _ => PersonalResult::Error {
            code: PersonalErrorCode::UnsupportedOperation,
            message: "Personal operation not implemented".to_owned(),
        },
    };

    PersonalResponse {
        request_id: request.request_id,
        result,
    }
}

#[cfg(test)]
mod tests;
