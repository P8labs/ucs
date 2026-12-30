use ucs_crypto::{
    Identity,
    auth::{generate_challenge, sign_challenge, verify_challenge},
};

const ADDRESS: &str = "alice.com";
const BINDING: [u8; 32] = [42; 32];

#[test]
fn signature_from_different_identity_is_rejected() {
    let alice = Identity::generate();
    let other = Identity::generate();

    let challenge = generate_challenge();

    let signature = sign_challenge(&other, ADDRESS, &challenge, &BINDING);

    assert!(
        verify_challenge(
            ADDRESS,
            &alice.public_key(),
            &challenge,
            &BINDING,
            &signature,
        )
        .is_err()
    );
}

#[test]
fn signature_cannot_be_replayed_for_new_challenge() {
    let identity = Identity::generate();

    let original = generate_challenge();
    let fresh = generate_challenge();

    assert_ne!(original, fresh);

    let signature = sign_challenge(&identity, ADDRESS, &original, &BINDING);

    assert!(
        verify_challenge(
            ADDRESS,
            &identity.public_key(),
            &fresh,
            &BINDING,
            &signature,
        )
        .is_err()
    );
}

#[test]
fn signature_cannot_be_replayed_on_new_tls_channel() {
    let identity = Identity::generate();
    let challenge = generate_challenge();

    let signature = sign_challenge(&identity, ADDRESS, &challenge, &BINDING);

    let different_binding = [43u8; 32];

    assert!(
        verify_challenge(
            ADDRESS,
            &identity.public_key(),
            &challenge,
            &different_binding,
            &signature,
        )
        .is_err()
    );
}

#[test]
fn signature_cannot_authenticate_different_address() {
    let identity = Identity::generate();
    let challenge = generate_challenge();

    let signature = sign_challenge(&identity, ADDRESS, &challenge, &BINDING);

    assert!(
        verify_challenge(
            "bob.com",
            &identity.public_key(),
            &challenge,
            &BINDING,
            &signature,
        )
        .is_err()
    );
}

#[test]
fn modified_signature_is_rejected() {
    let identity = Identity::generate();
    let challenge = generate_challenge();

    let mut signature = sign_challenge(&identity, ADDRESS, &challenge, &BINDING);

    signature[0] ^= 1;

    assert!(
        verify_challenge(
            ADDRESS,
            &identity.public_key(),
            &challenge,
            &BINDING,
            &signature,
        )
        .is_err()
    );
}
