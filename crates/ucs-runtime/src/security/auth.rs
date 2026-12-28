use tonic::{
    Status,
    metadata::{MetadataMap, MetadataValue},
};

use uuid::Uuid;

use super::InstanceToken;

pub const TOKEN_HEADER: &str = "x-ucs-instance-token";

pub const INSTANCE_HEADER: &str = "x-ucs-instance-id";

#[derive(Debug, Clone)]
pub struct InstanceAuth {
    instance_id: Uuid,

    token: InstanceToken,
}

impl InstanceAuth {
    pub fn new(instance_id: Uuid, token: InstanceToken) -> Self {
        Self { instance_id, token }
    }

    pub fn verify(&self, metadata: &MetadataMap) -> Result<(), Status> {
        let unauthorized = || Status::unauthenticated("Invalid plugin credentials");

        if metadata.get_all(TOKEN_HEADER).iter().count() != 1
            || metadata.get_all(INSTANCE_HEADER).iter().count() != 1
        {
            return Err(unauthorized());
        }

        let instance_id = metadata
            .get(INSTANCE_HEADER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(unauthorized)?;

        let token = metadata
            .get(TOKEN_HEADER)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(unauthorized)?;

        let candidate = InstanceToken::from_hex(token).map_err(|_| unauthorized())?;

        if instance_id != self.instance_id || !self.token.verify(&candidate) {
            return Err(unauthorized());
        }

        Ok(())
    }

    pub fn attach(&self, metadata: &mut MetadataMap) -> Result<(), Status> {
        let instance_id = self.instance_id.to_string();

        let token = self.token.to_hex();

        let instance_value = MetadataValue::try_from(instance_id.as_str())
            .map_err(|_| Status::internal("Invalid instance ID"))?;

        let mut token_value = MetadataValue::try_from(token.as_str())
            .map_err(|_| Status::internal("Invalid authentication token"))?;

        token_value.set_sensitive(true);

        metadata.insert(INSTANCE_HEADER, instance_value);

        metadata.insert(TOKEN_HEADER, token_value);

        Ok(())
    }
}
