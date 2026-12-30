use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AccountError {
    #[error("Account storage operation failed")]
    Storage,

    #[error("Account removal is pending")]
    RemovalPending,

    #[error("Another account operation is in progress")]
    Busy,

    #[error("Invalid plugin identifier")]
    InvalidPluginId,

    #[error("Invalid account display name")]
    InvalidDisplayName,

    #[error("Account not found")]
    NotFound,

    #[error("Account belongs to another plugin")]
    PluginMismatch,

    #[error("Account registry capacity reached")]
    CapacityReached,

    #[error("Account identifier collision")]
    IdentifierCollision,
}

pub type AccountResult<T> = Result<T, AccountError>;
