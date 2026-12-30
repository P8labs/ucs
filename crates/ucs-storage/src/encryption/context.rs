use super::error::{EncryptionError, EncryptionResult};

const DOMAIN: &[u8] = b"UCS-STORAGE-AEAD";

const MAX_NAMESPACE_SIZE: usize = 64;
const MAX_RECORD_ID_SIZE: usize = 4096;

#[derive(Debug, Clone, Copy)]
pub struct EncryptionContext<'a> {
    namespace: &'a str,
    record_id: &'a [u8],
}

impl<'a> EncryptionContext<'a> {
    pub fn new(namespace: &'a str, record_id: &'a [u8]) -> EncryptionResult<Self> {
        if namespace.is_empty()
            || namespace.len() > MAX_NAMESPACE_SIZE
            || record_id.is_empty()
            || record_id.len() > MAX_RECORD_ID_SIZE
        {
            return Err(EncryptionError::InvalidContext);
        }

        if !namespace.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_' || byte == b'-'
        }) {
            return Err(EncryptionError::InvalidContext);
        }

        Ok(Self {
            namespace,
            record_id,
        })
    }

    pub(super) fn encode(&self, version: u8) -> Vec<u8> {
        let namespace = self.namespace.as_bytes();

        let mut aad =
            Vec::with_capacity(DOMAIN.len() + 1 + 4 + namespace.len() + 4 + self.record_id.len());

        aad.extend_from_slice(DOMAIN);

        aad.push(version);

        aad.extend_from_slice(&(namespace.len() as u32).to_be_bytes());

        aad.extend_from_slice(namespace);

        aad.extend_from_slice(&(self.record_id.len() as u32).to_be_bytes());

        aad.extend_from_slice(self.record_id);

        aad
    }
}
