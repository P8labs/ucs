use chacha20poly1305::{
    Tag, XChaCha20Poly1305, XNonce,
    aead::{AeadInPlace, KeyInit},
};

use rand_core::{OsRng, RngCore};

use zeroize::Zeroizing;

use crate::{CryptoError, CryptoResult, Identity, storage::valid_address};

use super::{
    format::{CIPHERTEXT_SIZE, ENCRYPTED_IDENTITY_SIZE, HEADER_SIZE, IdentityHeader, NONCE_SIZE},
    kdf::{SALT_SIZE, derive_key},
};

const ENCRYPTION_CONTEXT: &[u8] = b"UCS-IDENTITY-ENCRYPTION-V1\0";

fn associated_data(address: &str, header: &[u8]) -> Vec<u8> {
    let mut data = Vec::with_capacity(ENCRYPTION_CONTEXT.len() + 4 + address.len() + header.len());

    data.extend_from_slice(ENCRYPTION_CONTEXT);

    data.extend_from_slice(&(address.len() as u32).to_be_bytes());

    data.extend_from_slice(address.as_bytes());

    data.extend_from_slice(header);

    data
}

pub fn encrypt_identity(
    identity: &Identity,
    address: &str,
    passphrase: &[u8],
) -> CryptoResult<[u8; ENCRYPTED_IDENTITY_SIZE]> {
    if !valid_address(address) {
        return Err(CryptoError::InvalidAddress);
    }

    let mut salt = [0u8; SALT_SIZE];
    let mut nonce = [0u8; NONCE_SIZE];

    OsRng
        .try_fill_bytes(&mut salt)
        .map_err(|_| CryptoError::RandomnessUnavailable)?;

    OsRng
        .try_fill_bytes(&mut nonce)
        .map_err(|_| CryptoError::RandomnessUnavailable)?;

    let header = IdentityHeader { salt, nonce };

    let header_bytes = header.encode();

    let key = derive_key(passphrase, &header.salt)?;

    let cipher =
        XChaCha20Poly1305::new_from_slice(&key[..]).map_err(|_| CryptoError::EncryptionFailed)?;

    let aad = associated_data(address, &header_bytes);

    let mut plaintext = Zeroizing::new(identity.private_key_bytes());

    let tag = cipher
        .encrypt_in_place_detached(XNonce::from_slice(&header.nonce), &aad, &mut plaintext[..])
        .map_err(|_| CryptoError::EncryptionFailed)?;

    let mut output = [0u8; ENCRYPTED_IDENTITY_SIZE];

    let ciphertext_end = HEADER_SIZE + CIPHERTEXT_SIZE;

    output[..HEADER_SIZE].copy_from_slice(&header_bytes);

    output[HEADER_SIZE..ciphertext_end].copy_from_slice(&plaintext[..]);

    output[ciphertext_end..].copy_from_slice(&tag);

    Ok(output)
}

pub fn decrypt_identity(bytes: &[u8], address: &str, passphrase: &[u8]) -> CryptoResult<Identity> {
    if !valid_address(address) {
        return Err(CryptoError::InvalidAddress);
    }

    let header = IdentityHeader::decode(bytes)?;

    let key = derive_key(passphrase, &header.salt)?;

    let cipher =
        XChaCha20Poly1305::new_from_slice(&key[..]).map_err(|_| CryptoError::DecryptionFailed)?;

    let aad = associated_data(address, &bytes[..HEADER_SIZE]);

    let ciphertext_end = HEADER_SIZE + CIPHERTEXT_SIZE;

    let mut plaintext = Zeroizing::new([0u8; CIPHERTEXT_SIZE]);

    plaintext.copy_from_slice(&bytes[HEADER_SIZE..ciphertext_end]);

    let tag = Tag::from_slice(&bytes[ciphertext_end..]);

    cipher
        .decrypt_in_place_detached(
            XNonce::from_slice(&header.nonce),
            &aad,
            &mut plaintext[..],
            tag,
        )
        .map_err(|_| CryptoError::DecryptionFailed)?;

    Ok(Identity::from_bytes(&plaintext))
}
