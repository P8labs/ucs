use ucs_crypto::{
    Identity,
    auth::{generate_challenge, sign_challenge, verify_challenge},
};

#[test]
fn valid_signature_is_accepted() {
    let identity = Identity::generate();
    let challenge = generate_challenge();

    let signature = sign_challenge(&identity, "alice.com", &challenge);

    assert!(verify_challenge("alice.com", &identity.public_key(), &challenge, &signature,).is_ok());
}

#[test]
fn incorrect_address_is_rejected() {
    let identity = Identity::generate();
    let challenge = generate_challenge();

    let signature = sign_challenge(&identity, "alice.com", &challenge);

    assert!(verify_challenge("bob.com", &identity.public_key(), &challenge, &signature,).is_err());
}

#[test]
fn incorrect_public_key_is_rejected() {
    let identity = Identity::generate();
    let attacker = Identity::generate();

    let challenge = generate_challenge();

    let signature = sign_challenge(&identity, "alice.com", &challenge);

    assert!(
        verify_challenge("alice.com", &attacker.public_key(), &challenge, &signature,).is_err()
    );
}

#[test]
fn replayed_signature_is_rejected() {
    let identity = Identity::generate();

    let original = [1u8; 32];
    let fresh = [2u8; 32];

    let signature = sign_challenge(&identity, "alice.com", &original);

    assert!(verify_challenge("alice.com", &identity.public_key(), &fresh, &signature,).is_err());
}

#[test]
fn modified_signature_is_rejected() {
    let identity = Identity::generate();
    let challenge = generate_challenge();

    let mut signature = sign_challenge(&identity, "alice.com", &challenge);

    signature[0] ^= 1;

    assert!(
        verify_challenge("alice.com", &identity.public_key(), &challenge, &signature,).is_err()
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

    assert!(verify_challenge("alice.com", &weak_key, &[0u8; 32], &[0u8; 64],).is_err());
}
