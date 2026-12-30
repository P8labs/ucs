use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct ClientConfig {
    pub server_name: String,
    pub ca_certificate: PathBuf,
}

impl ClientConfig {
    pub fn new(server_name: impl Into<String>, ca_certificate: impl Into<PathBuf>) -> Self {
        Self {
            server_name: server_name.into(),
            ca_certificate: ca_certificate.into(),
        }
    }
}
