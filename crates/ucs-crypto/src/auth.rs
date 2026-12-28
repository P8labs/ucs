use rand_core::{OsRng, RngCore};

use crate::{CryptoResult, Identity, identity::verify};

pub const CHALLENGE_SIZE: usize = 32;

const AUTH_CONTEXT: &[u8] = b"UCS-AUTH-V1\0";

pub fn generate_challenge() -> [u8; CHALLENGE_SIZE] {
    let mut challenge = [0u8; CHALLENGE_SIZE];

    OsRng.fill_bytes(&mut challenge);

    challenge
}

fn auth_payload(address: &str, public_key: &[u8; 32], challenge: &[u8; CHALLENGE_SIZE]) -> Vec<u8> {
    let mut payload = Vec::new();

    payload.extend_from_slice(AUTH_CONTEXT);

    payload.extend_from_slice(&(address.len() as u32).to_be_bytes());

    payload.extend_from_slice(address.as_bytes());
    payload.extend_from_slice(public_key);
    payload.extend_from_slice(challenge);

    payload
}

pub fn sign_challenge(
    identity: &Identity,
    address: &str,
    challenge: &[u8; CHALLENGE_SIZE],
) -> [u8; 64] {
    let payload = auth_payload(address, &identity.public_key(), challenge);

    identity.sign(&payload)
}

pub fn verify_challenge(
    address: &str,
    public_key: &[u8; 32],
    challenge: &[u8; CHALLENGE_SIZE],
    signature: &[u8; 64],
) -> CryptoResult<()> {
    let payload = auth_payload(address, public_key, challenge);

    verify(public_key, &payload, signature)
}
