use argon2::{Algorithm, Argon2, Params, Version};

use zeroize::Zeroizing;

use super::error::{KeyProtectionError, KeyProtectionResult};

pub(super) const SALT_SIZE: usize = 16;
pub(super) const DERIVED_KEY_SIZE: usize = 32;

const MEMORY_COST_KIB: u32 = 64 * 1024;
const TIME_COST: u32 = 3;
const PARALLELISM: u32 = 1;

pub const MIN_UNLOCK_SECRET_SIZE: usize = 12;
pub const MAX_UNLOCK_SECRET_SIZE: usize = 4096;

pub(super) fn derive_key(
    secret: &[u8],
    salt: &[u8; SALT_SIZE],
) -> KeyProtectionResult<Zeroizing<[u8; DERIVED_KEY_SIZE]>> {
    if secret.len() < MIN_UNLOCK_SECRET_SIZE || secret.len() > MAX_UNLOCK_SECRET_SIZE {
        return Err(KeyProtectionError::InvalidUnlockSecret);
    }

    let params = Params::new(
        MEMORY_COST_KIB,
        TIME_COST,
        PARALLELISM,
        Some(DERIVED_KEY_SIZE),
    )
    .map_err(|_| KeyProtectionError::KeyDerivationFailed)?;

    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut derived_key = Zeroizing::new([0u8; DERIVED_KEY_SIZE]);

    argon2
        .hash_password_into(secret, salt, &mut derived_key[..])
        .map_err(|_| KeyProtectionError::KeyDerivationFailed)?;

    Ok(derived_key)
}
