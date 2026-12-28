use super::ProcessState;

#[derive(Debug, Clone)]
pub struct PluginStatus {
    pub plugin_id: String,

    pub state: ProcessState,

    pub pid: Option<u32>,

    pub restart_attempts: u32,

    pub last_error: Option<String>,
}

impl PluginStatus {
    pub fn new(plugin_id: impl Into<String>) -> Self {
        Self {
            plugin_id: plugin_id.into(),

            state: ProcessState::Stopped,

            pid: None,

            restart_attempts: 0,

            last_error: None,
        }
    }
}
