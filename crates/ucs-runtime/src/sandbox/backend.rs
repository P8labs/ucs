use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxBackend {
    Bubblewrap { executable: PathBuf },
}
