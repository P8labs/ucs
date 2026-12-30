use ucs_crypto::{
    Identity,
    auth::{generate_challenge, sign_challenge, verify_challenge},
};

const TEST_BINDING: [u8; 32] = [42u8; 32];

#[test]
fn valid_signature_is_accepted() {
    let identity = Identity::generate();
    let challenge = generate_challenge();

    let signature = sign_challenge(&identity, "alice.com", &challenge, &TEST_BINDING);

    assert!(
        verify_challenge(
            "alice.com",
            &identity.public_key(),
            &challenge,
            &TEST_BINDING,
            &signature,
        )
        .is_ok()
    );
}

#[test]
fn incorrect_address_is_rejected() {
    let identity = Identity::generate();
    let challenge = generate_challenge();

    let signature = sign_challenge(&identity, "alice.com", &challenge, &TEST_BINDING);

    assert!(
        verify_challenge(
            "bob.com",
            &identity.public_key(),
            &challenge,
            &TEST_BINDING,
            &signature,
        )
        .is_err()
    );
}

#[test]
fn incorrect_public_key_is_rejected() {
    let identity = Identity::generate();
    let attacker = Identity::generate();

    let challenge = generate_challenge();

    let signature = sign_challenge(&identity, "alice.com", &challenge, &TEST_BINDING);

    assert!(
        verify_challenge(
            "alice.com",
            &attacker.public_key(),
            &challenge,
            &TEST_BINDING,
            &signature,
        )
        .is_err()
    );
}

#[test]
fn replayed_signature_is_rejected() {
    let identity = Identity::generate();

    let original = [1u8; 32];
    let fresh = [2u8; 32];

    let signature = sign_challenge(&identity, "alice.com", &original, &TEST_BINDING);

    assert!(
        verify_challenge(
            "alice.com",
            &identity.public_key(),
            &fresh,
            &TEST_BINDING,
            &signature,
        )
        .is_err()
    );
}

#[test]
fn modified_signature_is_rejected() {
    let identity = Identity::generate();
    let challenge = generate_challenge();

    let mut signature = sign_challenge(&identity, "alice.com", &challenge, &TEST_BINDING);

    signature[0] ^= 1;

    assert!(
        verify_challenge(
            "alice.com",
            &identity.public_key(),
            &challenge,
            &TEST_BINDING,
            &signature,
        )
        .is_err()
    );
}

#[test]
fn identity_can_be_restored() {
    let identity = Identity::generate();

    let restored = Identity::from_bytes(&identity.private_key_bytes());

    assert_eq!(identity.public_key(), restored.public_key(),);

    assert_eq!(identity.fingerprint(), restored.fingerprint(),);
}

#[test]
fn weak_public_key_is_rejected() {
    let mut weak_key = [0u8; 32];
    weak_key[0] = 1;

    assert!(
        verify_challenge(
            "alice.com",
            &weak_key,
            &[0u8; 32],
            &TEST_BINDING,
            &[0u8; 64],
        )
        .is_err()
    );
}

#[test]
fn different_channel_binding_is_rejected() {
    let identity = Identity::generate();

    let challenge = generate_challenge();

    let binding_a = [1u8; 32];
    let binding_b = [2u8; 32];

    let signature = sign_challenge(&identity, "alice.com", &challenge, &binding_a);

    assert!(
        verify_challenge(
            "alice.com",
            &identity.public_key(),
            &challenge,
            &binding_b,
            &signature,
        )
        .is_err()
    );
}

#[test]
fn modified_channel_binding_is_rejected() {
    let identity = Identity::generate();
    let challenge = generate_challenge();

    let binding = [7u8; 32];

    let signature = sign_challenge(&identity, "alice.com", &challenge, &binding);

    let mut modified = binding;

    modified[31] ^= 1;

    assert!(
        verify_challenge(
            "alice.com",
            &identity.public_key(),
            &challenge,
            &modified,
            &signature,
        )
        .is_err()
    );
}

#[test]
fn signatures_differ_between_channels() {
    let identity = Identity::generate();

    let challenge = generate_challenge();

    let first = sign_challenge(&identity, "alice.com", &challenge, &[1u8; 32]);

    let second = sign_challenge(&identity, "alice.com", &challenge, &[2u8; 32]);

    assert_ne!(first, second);
}
