use crate::domain::error::PlatformError;
use crate::domain::support::SupportCodes;
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};
use uuid::Uuid;

pub(crate) struct RandomSupportCodes;

impl SupportCodes for RandomSupportCodes {
    fn new_code(&self) -> Result<String, PlatformError> {
        let mut bytes = [0u8; 4];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| PlatformError::CodeNotSent)?;
        Ok(format!("{:06}", u32::from_le_bytes(bytes) % 1_000_000))
    }

    fn hash(&self, organization_id: &Uuid, code: &str) -> String {
        digest(&SHA256, format!("{organization_id}:{code}").as_bytes())
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}
