use uuid::Uuid;

use ucs_plugin_protocol::v1::PluginEvent;

#[derive(Debug, Clone)]
pub struct RuntimeEvent {
    pub plugin_id: String,
    pub instance_id: Uuid,
    pub event: PluginEvent,
}

impl RuntimeEvent {
    pub fn new(plugin_id: impl Into<String>, instance_id: Uuid, event: PluginEvent) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            instance_id,
            event,
        }
    }
}
