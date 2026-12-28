use tonic::{
    Code,
    metadata::{MetadataMap, MetadataValue},
};

use uuid::Uuid;

use ucs_runtime::security::{
    INSTANCE_HEADER, InstanceAuth, InstanceToken, TOKEN_HEADER, TOKEN_HEX_SIZE,
};

fn create_auth() -> InstanceAuth {
    InstanceAuth::new(Uuid::new_v4(), InstanceToken::generate().unwrap())
}

#[test]
fn generates_unique_tokens() {
    let first = InstanceToken::generate().unwrap();

    let second = InstanceToken::generate().unwrap();

    assert!(!first.verify(&second));

    assert_eq!(first.to_hex().len(), TOKEN_HEX_SIZE,);
}

#[test]
fn token_roundtrip() {
    let original = InstanceToken::generate().unwrap();

    let encoded = original.to_hex();

    let decoded = InstanceToken::from_hex(&encoded).unwrap();

    assert!(original.verify(&decoded));
}

#[test]
fn rejects_invalid_token_encoding() {
    assert!(InstanceToken::from_hex("invalid").is_err());

    assert!(InstanceToken::from_hex(&"z".repeat(TOKEN_HEX_SIZE),).is_err());
}

#[test]
fn token_debug_is_redacted() {
    let token = InstanceToken::generate().unwrap();

    let encoded = token.to_hex();

    let debug = format!("{token:?}");

    assert!(!debug.contains(encoded.as_str()));

    assert!(debug.contains("REDACTED"));
}

#[test]
fn accepts_valid_credentials() {
    let auth = create_auth();

    let mut metadata = MetadataMap::new();

    auth.attach(&mut metadata).unwrap();

    assert!(auth.verify(&metadata).is_ok());
}

#[test]
fn rejects_missing_credentials() {
    let auth = create_auth();

    let metadata = MetadataMap::new();

    let error = auth.verify(&metadata).unwrap_err();

    assert_eq!(error.code(), Code::Unauthenticated,);
}

#[test]
fn rejects_incorrect_token() {
    let auth = create_auth();

    let mut metadata = MetadataMap::new();

    auth.attach(&mut metadata).unwrap();

    let incorrect = InstanceToken::generate().unwrap().to_hex();

    metadata.insert(
        TOKEN_HEADER,
        MetadataValue::try_from(incorrect.as_str()).unwrap(),
    );

    let error = auth.verify(&metadata).unwrap_err();

    assert_eq!(error.code(), Code::Unauthenticated,);
}

#[test]
fn rejects_incorrect_instance_id() {
    let auth = create_auth();

    let mut metadata = MetadataMap::new();

    auth.attach(&mut metadata).unwrap();

    let incorrect = Uuid::new_v4().to_string();

    metadata.insert(
        INSTANCE_HEADER,
        MetadataValue::try_from(incorrect.as_str()).unwrap(),
    );

    let error = auth.verify(&metadata).unwrap_err();

    assert_eq!(error.code(), Code::Unauthenticated,);
}

#[test]
fn rejects_credentials_from_previous_instance() {
    let previous = create_auth();

    let current = create_auth();

    let mut metadata = MetadataMap::new();

    previous.attach(&mut metadata).unwrap();

    assert_eq!(
        current.verify(&metadata).unwrap_err().code(),
        Code::Unauthenticated,
    );
}

#[test]
fn rejects_duplicate_credentials() {
    let auth = create_auth();

    let mut metadata = MetadataMap::new();

    auth.attach(&mut metadata).unwrap();

    let duplicate = metadata.get(TOKEN_HEADER).unwrap().clone();

    metadata.append(TOKEN_HEADER, duplicate);

    assert_eq!(
        auth.verify(&metadata).unwrap_err().code(),
        Code::Unauthenticated,
    );
}
