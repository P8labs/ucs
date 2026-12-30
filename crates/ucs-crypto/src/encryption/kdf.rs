use argon2::{Algorithm, Argon2, Params, Version};

use zeroize::Zeroizing;

use crate::{CryptoError, CryptoResult};

pub const SALT_SIZE: usize = 16;
pub const KEY_SIZE: usize = 32;

pub const MAX_PASSPHRASE_SIZE: usize = 1024;

const MEMORY_COST: u32 = 64 * 1024;
const TIME_COST: u32 = 3;
const PARALLELISM: u32 = 1;

pub(super) fn derive_key(
    passphrase: &[u8],
    salt: &[u8; SALT_SIZE],
) -> CryptoResult<Zeroizing<[u8; KEY_SIZE]>> {
    if passphrase.is_empty() {
        return Err(CryptoError::EmptyPassphrase);
    }

    if passphrase.len() > MAX_PASSPHRASE_SIZE {
        return Err(CryptoError::PassphraseTooLong);
    }

    let params = Params::new(MEMORY_COST, TIME_COST, PARALLELISM, Some(KEY_SIZE))
        .map_err(|_| CryptoError::KeyDerivationFailed)?;

    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut key = Zeroizing::new([0u8; KEY_SIZE]);

    argon2
        .hash_password_into(passphrase, salt, &mut key[..])
        .map_err(|_| CryptoError::KeyDerivationFailed)?;

    Ok(key)
}
