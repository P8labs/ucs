use prost::Message;

use ucs_plugin_protocol::{
    API_VERSION, SUPPORTED_API_VERSIONS, negotiate_api_version,
    v1::{Capability, InitializeRequest, PluginHello, PluginInfo},
};

#[test]
fn compatible_api_version() {
    let result = negotiate_api_version(SUPPORTED_API_VERSIONS, &[1]);

    assert_eq!(result, Some(API_VERSION));
}

#[test]
fn highest_common_version_is_selected() {
    let result = negotiate_api_version(&[1, 2, 3], &[1, 2]);

    assert_eq!(result, Some(2));
}

#[test]
fn incompatible_api_version() {
    let result = negotiate_api_version(&[1], &[2, 3]);

    assert_eq!(result, None);
}

#[test]
fn empty_version_list_is_rejected() {
    let result = negotiate_api_version(&[1], &[]);

    assert_eq!(result, None);
}

#[test]
fn zero_version_is_rejected() {
    let result = negotiate_api_version(&[0], &[0]);

    assert_eq!(result, None);
}

#[test]
fn plugin_hello_roundtrip() {
    let hello = PluginHello {
        info: Some(PluginInfo {
            id: "org.ucs.echo".into(),
            name: "Echo".into(),
            version: "0.1.0".into(),
            description: "UCS test plugin".into(),
            implementation_language: "rust".into(),
        }),

        supported_api_versions: vec![API_VERSION],

        capabilities: vec![Capability::SendText as i32, Capability::ReceiveText as i32],
    };

    let bytes = hello.encode_to_vec();

    let decoded = PluginHello::decode(bytes.as_slice()).unwrap();

    assert_eq!(hello, decoded);
}

#[test]
fn initialize_request_roundtrip() {
    let request = InitializeRequest {
        api_version: API_VERSION,
        instance_id: "test-instance".into(),
        host_version: "0.1.0".into(),
        data_directory: "/data".into(),
    };

    let bytes = request.encode_to_vec();

    let decoded = InitializeRequest::decode(bytes.as_slice()).unwrap();

    assert_eq!(request, decoded);
}
