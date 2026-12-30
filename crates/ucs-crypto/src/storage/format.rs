use crate::{
    CryptoError, CryptoResult,
    encryption::{ENCRYPTED_IDENTITY_SIZE, FORMAT_VERSION, is_encrypted_identity},
    identity::PRIVATE_KEY_SIZE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityFormat {
    Legacy,
    EncryptedV1,
}

pub(super) fn detect_format(bytes: &[u8]) -> CryptoResult<IdentityFormat> {
    if bytes.len() == PRIVATE_KEY_SIZE {
        return Ok(IdentityFormat::Legacy);
    }

    if is_encrypted_identity(bytes) {
        let version = bytes
            .get(8)
            .copied()
            .ok_or(CryptoError::InvalidEncryptedIdentity)?;

        if version != FORMAT_VERSION {
            return Err(CryptoError::UnsupportedIdentityVersion(version));
        }

        if bytes.len() != ENCRYPTED_IDENTITY_SIZE {
            return Err(CryptoError::InvalidEncryptedIdentity);
        }

        return Ok(IdentityFormat::EncryptedV1);
    }

    Err(CryptoError::UnknownIdentityFormat)
}
