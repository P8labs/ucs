use anyhow::{Context, Result, ensure};

use ed25519_dalek::VerifyingKey;

#[derive(Debug, Clone)]
pub struct OwnerIdentity {
    address: String,
    public_key: [u8; 32],
}

impl OwnerIdentity {
    pub fn new(address: String, public_key_hex: &str) -> Result<Self> {
        ensure!(valid_address(&address), "Invalid owner address");

        ensure!(
            public_key_hex.len() == 64,
            "Owner public key must contain \
             exactly 64 hexadecimal characters"
        );

        let mut public_key = [0u8; 32];

        hex::decode_to_slice(public_key_hex, &mut public_key)
            .context("Invalid owner public key")?;

        let key = VerifyingKey::from_bytes(&public_key).context("Invalid Ed25519 public key")?;

        ensure!(!key.is_weak(), "Weak Ed25519 public key");

        Ok(Self {
            address,
            public_key,
        })
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn matches(&self, address: &str, public_key: &[u8; 32]) -> bool {
        self.address == address && self.public_key == *public_key
    }
}

fn valid_address(address: &str) -> bool {
    if address.is_empty() || address.len() > 253 {
        return false;
    }

    address.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use ed25519_dalek::SigningKey;

    fn key() -> String {
        hex::encode(
            SigningKey::from_bytes(&[1u8; 32])
                .verifying_key()
                .to_bytes(),
        )
    }

    #[test]
    fn accepts_valid_owner() {
        assert!(OwnerIdentity::new("priyanshu.com".into(), &key(),).is_ok());
    }

    #[test]
    fn rejects_empty_address() {
        assert!(OwnerIdentity::new(String::new(), &key(),).is_err());
    }

    #[test]
    fn rejects_invalid_address() {
        assert!(OwnerIdentity::new("invalid address".into(), &key(),).is_err());
    }

    #[test]
    fn rejects_short_key() {
        assert!(OwnerIdentity::new("priyanshu.com".into(), "1234",).is_err());
    }

    #[test]
    fn rejects_invalid_hex() {
        assert!(OwnerIdentity::new("priyanshu.com".into(), &"z".repeat(64),).is_err());
    }

    #[test]
    fn rejects_weak_key() {
        assert!(OwnerIdentity::new("priyanshu.com".into(), &"00".repeat(32),).is_err());
    }
}
