use ucs_protocol::personal::{PersonalErrorCode, PersonalResult};

use super::error::AccountError;

pub(super) fn account_error(error: AccountError) -> PersonalResult {
    let code = match error {
        AccountError::InvalidPluginId | AccountError::InvalidDisplayName => {
            PersonalErrorCode::InvalidArgument
        }

        AccountError::Storage => PersonalErrorCode::Internal,

        AccountError::RemovalPending => PersonalErrorCode::AccountBusy,
        AccountError::Busy => PersonalErrorCode::AccountBusy,
        AccountError::NotFound => PersonalErrorCode::NotFound,

        AccountError::PluginMismatch => PersonalErrorCode::PermissionDenied,

        AccountError::CapacityReached => PersonalErrorCode::ResourceExhausted,

        AccountError::IdentifierCollision => PersonalErrorCode::Internal,
    };

    PersonalResult::Error {
        code,
        message: error.to_string(),
    }
}

pub(super) fn operation_error(
    code: PersonalErrorCode,
    message: impl Into<String>,
) -> Box<PersonalResult> {
    Box::new(PersonalResult::Error {
        code,
        message: message.into(),
    })
}
