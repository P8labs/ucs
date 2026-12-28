pub mod version;

pub mod v1 {
    tonic::include_proto!("ucs.plugin.v1");
}

pub use version::{API_VERSION, SUPPORTED_API_VERSIONS, negotiate_api_version};

pub const MAX_GRPC_MESSAGE_SIZE: usize = 1024 * 1024;

pub const MAX_TEXT_SIZE: usize = 16 * 1024;

pub const MAX_HISTORY_LIMIT: u32 = 100;
