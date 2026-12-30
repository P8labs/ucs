use ucs_protocol::personal::{PersonalErrorCode, PersonalResult};

use super::error::AccountError;

pub(super) fn account_error(error: AccountError) -> PersonalResult {
    let code = match error {
        AccountError::InvalidPluginId | AccountError::InvalidDisplayName => {
            PersonalErrorCode::InvalidArgument
        }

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
) -> PersonalResult {
    PersonalResult::Error {
        code,
        message: message.into(),
    }
}
