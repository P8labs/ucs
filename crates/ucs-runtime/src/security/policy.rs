use std::collections::HashSet;

use ucs_models::Capability;

use ucs_plugin_protocol::v1::{
    Capability as ProtoCapability, MessageStatus, host_command::Command, message_content,
    plugin_event::Event,
};

use crate::{RuntimeError, RuntimeResult, manifest::PluginManifest};

use super::{
    PermissionGrant, PluginApproval, command_capability, event_capability, from_proto_capability,
};

#[derive(Debug, Clone)]
pub struct AuthorizationPolicy {
    permissions: PermissionGrant,

    declared: HashSet<Capability>,

    approved: HashSet<Capability>,

    effective: HashSet<Capability>,
}

impl AuthorizationPolicy {
    pub fn new(manifest: &PluginManifest, approval: &PluginApproval) -> RuntimeResult<Self> {
        approval.validate(manifest)?;

        Ok(Self {
            permissions: approval.permissions.clone(),

            declared: manifest.capabilities.provides.iter().copied().collect(),

            approved: approval.capabilities.clone(),

            effective: HashSet::new(),
        })
    }

    pub fn permissions(&self) -> &PermissionGrant {
        &self.permissions
    }

    pub fn allows(&self, capability: Capability) -> bool {
        self.effective.contains(&capability)
    }

    pub fn effective_capabilities(&self) -> &HashSet<Capability> {
        &self.effective
    }
}

impl AuthorizationPolicy {
    pub fn negotiate(&mut self, advertised: &[ProtoCapability]) -> RuntimeResult<()> {
        self.effective.clear();

        let mut effective = HashSet::new();

        for capability in advertised {
            let capability =
                from_proto_capability(*capability).ok_or(RuntimeError::UndeclaredCapability)?;

            if !self.declared.contains(&capability) {
                return Err(RuntimeError::UndeclaredCapability);
            }

            if self.approved.contains(&capability) {
                effective.insert(capability);
            }
        }

        self.effective = effective;

        Ok(())
    }

    pub fn require(&self, capability: Capability) -> RuntimeResult<()> {
        if !self.allows(capability) {
            return Err(RuntimeError::CapabilityDenied(capability));
        }

        Ok(())
    }
}

impl AuthorizationPolicy {
    pub fn authorize_command(&self, command: &Command) -> RuntimeResult<()> {
        if let Command::SendMessage(request) = command {
            match request
                .content
                .as_ref()
                .and_then(|content| content.content.as_ref())
            {
                Some(message_content::Content::Text(_))
                | Some(message_content::Content::Attachment(_)) => {}

                _ => {
                    return Err(RuntimeError::Protocol(
                        "Unsupported outgoing message content".into(),
                    ));
                }
            }
        }

        if let Some(capability) = command_capability(command) {
            self.require(capability)?;
        }

        Ok(())
    }
}

impl AuthorizationPolicy {
    pub fn authorize_event(&self, event: &Event) -> RuntimeResult<()> {
        if let Some(capability) = event_capability(event) {
            self.require(capability)?;
        }

        if let Event::MessageStatusChanged(update) = event {
            match MessageStatus::try_from(update.status) {
                Ok(MessageStatus::Read) => {
                    self.require(Capability::ReadReceipts)?;
                }

                Ok(MessageStatus::Delivered) => {
                    self.require(Capability::DeliveryReceipts)?;
                }

                Ok(
                    MessageStatus::Pending
                    | MessageStatus::Sent
                    | MessageStatus::Failed
                    | MessageStatus::Unknown,
                ) => {}

                _ => {
                    return Err(RuntimeError::Protocol("Invalid message status".into()));
                }
            }
        }

        Ok(())
    }
}
