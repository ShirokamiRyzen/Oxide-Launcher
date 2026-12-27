use crate::models::{Account, AccountKind};
use md5::{Digest, Md5};
use uuid::Uuid;

/// Computes the exact Minecraft offline UUID v3: `UUID.nameUUIDFromBytes("OfflinePlayer:" + username)`.
pub fn offline_uuid(username: &str) -> String {
    let input = format!("OfflinePlayer:{}", username);
    let mut hasher = Md5::new();
    hasher.update(input.as_bytes());
    let mut bytes: [u8; 16] = hasher.finalize().into();

    // Set version to 3 (name-based MD5)
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    // Set variant to RFC 4122
    bytes[8] = (bytes[8] & 0x3f) | 0x80;

    Uuid::from_bytes(bytes).hyphenated().to_string()
}

pub fn create_offline_account(username: &str) -> Account {
    let trimmed = username.trim();
    Account {
        id: Uuid::new_v4().to_string(),
        username: trimmed.to_string(),
        uuid: offline_uuid(trimmed),
        kind: AccountKind::Offline,
        custom_cape_path: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_offline_uuid_steve() {
        // Standard Minecraft OfflinePlayer:Steve UUID v3
        assert_eq!(
            offline_uuid("Steve"),
            "5627dd98-e6be-3c21-b8a8-e92344183641"
        );
    }
}
