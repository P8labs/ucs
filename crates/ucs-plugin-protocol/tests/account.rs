use prost::Message;

use ucs_plugin_protocol::v1::{
    Account, AccountOperationResponse, AccountStatus, AuthChallenge, AuthSubmitRequest,
    CancelResponse, Capability, ConnectAccountRequest, QrCodeChallenge, RestoreAccountRequest,
    TextInputChallenge, TextInputResponse, auth_challenge, auth_submit_request,
};

const ACCOUNT_ID: &str = "550e8400-e29b-41d4-a716-446655440000";

const CHALLENGE_ID: &str = "550e8400-e29b-41d4-a716-446655440001";

#[test]
fn account_roundtrip() {
    let account = Account {
        id: ACCOUNT_ID.into(),
        plugin_id: "org.ucs.whatsapp".into(),
        display_name: "Personal".into(),
        external_id: Some("test-user".into()),
        status: AccountStatus::Connected as i32,
        capabilities: vec![Capability::SendText as i32, Capability::ReceiveText as i32],
    };

    let bytes = account.encode_to_vec();

    let decoded = Account::decode(bytes.as_slice()).unwrap();

    assert_eq!(account, decoded);
}

#[test]
fn connect_account_roundtrip() {
    let request = ConnectAccountRequest {
        account_id: ACCOUNT_ID.into(),
        display_name: "Personal".into(),
    };

    let bytes = request.encode_to_vec();

    let decoded = ConnectAccountRequest::decode(bytes.as_slice()).unwrap();

    assert_eq!(request, decoded);
}

#[test]
fn restore_account_roundtrip() {
    let request = RestoreAccountRequest {
        account_id: ACCOUNT_ID.into(),
    };

    let bytes = request.encode_to_vec();

    let decoded = RestoreAccountRequest::decode(bytes.as_slice()).unwrap();

    assert_eq!(request, decoded);
}

#[test]
fn qr_challenge_roundtrip() {
    let challenge = AuthChallenge {
        account_id: ACCOUNT_ID.into(),
        challenge_id: CHALLENGE_ID.into(),
        expires_at: Some(1800000000000),

        challenge: Some(auth_challenge::Challenge::QrCode(QrCodeChallenge {
            payload: "test-qr-payload".into(),
        })),
    };

    let bytes = challenge.encode_to_vec();

    let decoded = AuthChallenge::decode(bytes.as_slice()).unwrap();

    assert_eq!(challenge, decoded);
}

#[test]
fn password_challenge_roundtrip() {
    let challenge = AuthChallenge {
        account_id: ACCOUNT_ID.into(),
        challenge_id: CHALLENGE_ID.into(),
        expires_at: None,

        challenge: Some(auth_challenge::Challenge::TextInput(TextInputChallenge {
            prompt: "Enter password".into(),
            placeholder: String::new(),
            secret: true,
        })),
    };

    let bytes = challenge.encode_to_vec();

    let decoded = AuthChallenge::decode(bytes.as_slice()).unwrap();

    assert_eq!(challenge, decoded);
}

#[test]
fn auth_submit_roundtrip() {
    let request = AuthSubmitRequest {
        account_id: ACCOUNT_ID.into(),
        challenge_id: CHALLENGE_ID.into(),

        response: Some(auth_submit_request::Response::TextInput(
            TextInputResponse {
                value: "dummy-test-value".into(),
            },
        )),
    };

    let bytes = request.encode_to_vec();

    let decoded = AuthSubmitRequest::decode(bytes.as_slice()).unwrap();

    assert_eq!(request, decoded);
}

#[test]
fn auth_cancel_roundtrip() {
    let request = AuthSubmitRequest {
        account_id: ACCOUNT_ID.into(),
        challenge_id: CHALLENGE_ID.into(),

        response: Some(auth_submit_request::Response::Cancel(CancelResponse {})),
    };

    let bytes = request.encode_to_vec();

    let decoded = AuthSubmitRequest::decode(bytes.as_slice()).unwrap();

    assert_eq!(request, decoded);
}

#[test]
fn failed_account_operation_roundtrip() {
    let response = AccountOperationResponse {
        account_id: ACCOUNT_ID.into(),
        accepted: false,
        error_message: Some("Session expired".into()),
    };

    let bytes = response.encode_to_vec();

    let decoded = AccountOperationResponse::decode(bytes.as_slice()).unwrap();

    assert_eq!(response, decoded);
}
