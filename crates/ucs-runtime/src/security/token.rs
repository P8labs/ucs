use std::fmt;

use rand_core::{OsRng, RngCore};

use subtle::ConstantTimeEq;

use zeroize::Zeroizing;

use crate::{RuntimeError, RuntimeResult};

pub const TOKEN_SIZE: usize = 32;

pub const TOKEN_HEX_SIZE: usize = TOKEN_SIZE * 2;

#[derive(Clone)]
pub struct InstanceToken {
    bytes: Zeroizing<[u8; TOKEN_SIZE]>,
}

impl InstanceToken {
    pub fn generate() -> RuntimeResult<Self> {
        let mut bytes = Zeroizing::new([0_u8; TOKEN_SIZE]);

        OsRng
            .try_fill_bytes(&mut bytes[..])
            .map_err(|_| RuntimeError::TokenGenerationFailed)?;

        Ok(Self { bytes })
    }

    pub fn from_hex(value: &str) -> RuntimeResult<Self> {
        if value.len() != TOKEN_HEX_SIZE {
            return Err(RuntimeError::InvalidToken);
        }

        let mut bytes = Zeroizing::new([0_u8; TOKEN_SIZE]);

        hex::decode_to_slice(value, &mut bytes[..]).map_err(|_| RuntimeError::InvalidToken)?;

        Ok(Self { bytes })
    }

    pub fn to_hex(&self) -> Zeroizing<String> {
        Zeroizing::new(hex::encode(&self.bytes[..]))
    }

    pub fn verify(&self, candidate: &Self) -> bool {
        bool::from(self.bytes[..].ct_eq(&candidate.bytes[..]))
    }
}

impl fmt::Debug for InstanceToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("InstanceToken([REDACTED])")
    }
}
