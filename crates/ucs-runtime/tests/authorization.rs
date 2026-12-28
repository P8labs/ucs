use ucs_models::Capability;

use ucs_plugin_protocol::v1::{
    AttachmentContent, Capability as ProtoCapability, HealthRequest, ListMessagesRequest,
    MessageContent, SendMessageRequest, TextContent, host_command::Command, message_content,
};

use ucs_runtime::{
    RuntimeError,
    manifest::{PluginManifest, parse_manifest},
    security::{AuthorizationPolicy, PluginApproval},
};

fn manifest() -> PluginManifest {
    parse_manifest(
        r#"
manifest_version = 1

[plugin]
id = "org.ucs.echo"
name = "Echo"
version = "0.1.0"
api_versions = [1]

[runtime]
type = "native"
entrypoint = "ucs-echo"

[capabilities]
provides = [
    "send_text",
    "receive_text",
    "fetch_history",
    "send_attachments",
]

[permissions]
network = true
persistent_storage = true
"#,
    )
    .unwrap()
}

fn text_command() -> Command {
    Command::SendMessage(SendMessageRequest {
        content: Some(MessageContent {
            content: Some(message_content::Content::Text(TextContent {
                text: "Hello UCS".into(),
            })),
        }),

        ..Default::default()
    })
}

#[test]
fn defaults_to_denied_permissions() {
    let manifest = manifest();

    let approval = PluginApproval::denied(&manifest);

    assert!(!approval.permissions.network);

    assert!(!approval.permissions.persistent_storage);

    assert!(approval.capabilities.is_empty());
}

#[test]
fn rejects_approval_for_another_plugin() {
    let manifest = manifest();

    let mut approval = PluginApproval::denied(&manifest);

    approval.plugin_id = "org.ucs.other".into();

    assert!(matches!(
        approval.validate(&manifest),
        Err(RuntimeError::InvalidApproval)
    ));
}

#[test]
fn rejects_approval_for_another_version() {
    let manifest = manifest();

    let mut approval = PluginApproval::denied(&manifest);

    approval.plugin_version = "2.0.0".into();

    assert!(matches!(
        approval.validate(&manifest),
        Err(RuntimeError::InvalidApproval)
    ));
}

#[test]
fn rejects_undeclared_permission_grant() {
    let mut manifest = manifest();

    manifest.permissions.network = false;

    let mut approval = PluginApproval::denied(&manifest);

    approval.permissions.network = true;

    assert!(matches!(
        approval.validate(&manifest),
        Err(RuntimeError::InvalidApproval)
    ));
}

#[test]
fn rejects_undeclared_capability_grant() {
    let manifest = manifest();

    let mut approval = PluginApproval::denied(&manifest);

    approval.capabilities.insert(Capability::Presence);

    assert!(matches!(
        approval.validate(&manifest),
        Err(RuntimeError::InvalidApproval)
    ));
}

#[test]
fn negotiates_effective_capabilities() {
    let manifest = manifest();

    let mut approval = PluginApproval::denied(&manifest);

    approval
        .capabilities
        .extend([Capability::SendText, Capability::ReceiveText]);

    let mut policy = AuthorizationPolicy::new(&manifest, &approval).unwrap();

    policy
        .negotiate(&[ProtoCapability::SendText, ProtoCapability::FetchHistory])
        .unwrap();

    assert!(policy.allows(Capability::SendText,));

    assert!(!policy.allows(Capability::ReceiveText,));

    assert!(!policy.allows(Capability::FetchHistory,));
}

#[test]
fn rejects_undeclared_advertised_capability() {
    let manifest = manifest();

    let approval = PluginApproval::denied(&manifest);

    let mut policy = AuthorizationPolicy::new(&manifest, &approval).unwrap();

    assert!(matches!(
        policy.negotiate(&[ProtoCapability::Presence,]),
        Err(RuntimeError::UndeclaredCapability)
    ));

    assert!(policy.effective_capabilities().is_empty());
}

#[test]
fn allows_approved_text_command() {
    let manifest = manifest();

    let mut approval = PluginApproval::denied(&manifest);

    approval.capabilities.insert(Capability::SendText);

    let mut policy = AuthorizationPolicy::new(&manifest, &approval).unwrap();

    policy.negotiate(&[ProtoCapability::SendText]).unwrap();

    assert!(policy.authorize_command(&text_command(),).is_ok());
}

#[test]
fn denies_unapproved_text_command() {
    let manifest = manifest();

    let approval = PluginApproval::denied(&manifest);

    let mut policy = AuthorizationPolicy::new(&manifest, &approval).unwrap();

    policy.negotiate(&[ProtoCapability::SendText]).unwrap();

    assert!(matches!(
        policy.authorize_command(&text_command(),),
        Err(RuntimeError::CapabilityDenied(Capability::SendText))
    ));
}

#[test]
fn denies_unapproved_history_command() {
    let manifest = manifest();

    let approval = PluginApproval::denied(&manifest);

    let policy = AuthorizationPolicy::new(&manifest, &approval).unwrap();

    let command = Command::ListMessages(ListMessagesRequest::default());

    assert!(matches!(
        policy.authorize_command(&command),
        Err(RuntimeError::CapabilityDenied(Capability::FetchHistory))
    ));
}

#[test]
fn allows_health_without_capabilities() {
    let manifest = manifest();

    let approval = PluginApproval::denied(&manifest);

    let policy = AuthorizationPolicy::new(&manifest, &approval).unwrap();

    assert!(
        policy
            .authorize_command(&Command::Health(HealthRequest {}),)
            .is_ok()
    );
}

#[test]
fn denies_attachments_with_text_only_grant() {
    let manifest = manifest();

    let mut approval = PluginApproval::denied(&manifest);

    approval.capabilities.insert(Capability::SendText);

    let mut policy = AuthorizationPolicy::new(&manifest, &approval).unwrap();

    policy
        .negotiate(&[ProtoCapability::SendText, ProtoCapability::SendAttachments])
        .unwrap();

    let command = Command::SendMessage(SendMessageRequest {
        content: Some(MessageContent {
            content: Some(message_content::Content::Attachment(
                AttachmentContent::default(),
            )),
        }),

        ..Default::default()
    });

    assert!(matches!(
        policy.authorize_command(&command),
        Err(RuntimeError::CapabilityDenied(Capability::SendAttachments))
    ));
}

#[test]
fn rejects_missing_message_content() {
    let manifest = manifest();

    let approval = PluginApproval::denied(&manifest);

    let policy = AuthorizationPolicy::new(&manifest, &approval).unwrap();

    let command = Command::SendMessage(SendMessageRequest::default());

    assert!(matches!(
        policy.authorize_command(&command),
        Err(RuntimeError::Protocol(_))
    ));
}

#[test]
fn denies_unapproved_message_event() {
    use ucs_plugin_protocol::v1::{MessageReceived, plugin_event::Event};

    let manifest = manifest();

    let approval = PluginApproval::denied(&manifest);

    let policy = AuthorizationPolicy::new(&manifest, &approval).unwrap();

    let event = Event::MessageReceived(MessageReceived::default());

    assert!(matches!(
        policy.authorize_event(&event),
        Err(RuntimeError::CapabilityDenied(Capability::ReceiveText))
    ));
}

#[test]
fn denies_unapproved_read_receipt() {
    use ucs_plugin_protocol::v1::{MessageStatus, MessageStatusChanged, plugin_event::Event};

    let manifest = manifest();

    let approval = PluginApproval::denied(&manifest);

    let policy = AuthorizationPolicy::new(&manifest, &approval).unwrap();

    let event = Event::MessageStatusChanged(MessageStatusChanged {
        status: MessageStatus::Read as i32,

        ..Default::default()
    });

    assert!(matches!(
        policy.authorize_event(&event),
        Err(RuntimeError::CapabilityDenied(Capability::ReadReceipts))
    ));
}
