use sha2::{Digest, Sha256};

// API keys are capped by the current account role.
// read_only → 映射为 Role::Member，仅能访问需要 AuthUser 的公开内容 API。
// read_write → 映射为 Role::Admin，可访问 /api/v1/admin/* 管理操作。
// 未指定时默认为 "read_only"。

/// Accept explicit offsets and legacy UTC timestamps without an offset.
#[must_use]
pub fn parse_expiry(value: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    if let Ok(date) = chrono::DateTime::parse_from_rfc3339(value) {
        return Some(date.to_utc());
    }
    ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S%.f"]
        .iter()
        .find_map(|format| chrono::NaiveDateTime::parse_from_str(value, format).ok())
        .map(|date| date.and_utc())
}

const KEY_PREFIX: &str = "col_";

#[must_use]
pub fn valid_key_format(key: &str) -> bool {
    key.strip_prefix(KEY_PREFIX).is_some_and(|suffix| {
        suffix.len() == 64 && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

/// 生成新的 API Key
/// 返回：(完整明文key仅展示一次, `key_prefix`, `key_hash`)
#[must_use]
pub fn generate_api_key_and_hash() -> (String, String, String) {
    let random_bytes: [u8; 32] = rand::random();
    let raw = format!("{KEY_PREFIX}{}", hex::encode(random_bytes));
    // 取前 12 个字符作为前缀，用于 UI 展示：col_xxxxxxxx
    let prefix = raw[..12].to_string();
    let hash = hex::encode(Sha256::digest(raw.as_bytes()));
    (raw, prefix, hash)
}

/// 计算给定明文 key 的 SHA-256 hash
#[must_use]
pub fn hash_api_key(plaintext: &str) -> String {
    hex::encode(Sha256::digest(plaintext.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_respects_offsets_and_legacy_utc() {
        let utc = parse_expiry("2026-12-01T00:00:00Z").unwrap();
        for value in [
            "2026-12-01T08:00:00+08:00",
            "2026-12-01T00:00:00",
            "2026-12-01 00:00:00",
        ] {
            assert_eq!(parse_expiry(value), Some(utc));
        }
        assert!(parse_expiry("invalid").is_none());
    }

    #[test]
    fn generated_key_starts_with_col_prefix() {
        let (raw, _, _) = generate_api_key_and_hash();
        assert!(raw.starts_with("col_"));
        assert!(valid_key_format(&raw));
        assert!(!valid_key_format(&raw.replace("col_", "old_")));
        assert!(!valid_key_format(&raw[..67]));
        assert!(!valid_key_format(&format!("col_{}", "z".repeat(64))));
    }

    #[test]
    fn generated_key_has_expected_length() {
        let (raw, _, _) = generate_api_key_and_hash();
        // "col_" (4) + 64 hex chars = 68
        assert_eq!(raw.len(), 68);
    }

    #[test]
    fn prefix_is_first_twelve_chars() {
        let (raw, prefix, _) = generate_api_key_and_hash();
        assert_eq!(prefix, &raw[..12]);
    }

    #[test]
    fn hash_is_sha256_hex() {
        let (_, _, hash) = generate_api_key_and_hash();
        assert_eq!(hash.len(), 64);
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn hash_matches_manual_computation() {
        let (raw, _, hash) = generate_api_key_and_hash();
        assert_eq!(hash, hash_api_key(&raw));
    }

    #[test]
    fn hash_api_key_deterministic() {
        let h1 = hash_api_key("test_key");
        let h2 = hash_api_key("test_key");
        assert_eq!(h1, h2);
    }

    #[test]
    fn different_keys_produce_different_hashes() {
        let h1 = hash_api_key("key_a");
        let h2 = hash_api_key("key_b");
        assert_ne!(h1, h2);
    }

    #[test]
    fn two_generated_keys_are_unique() {
        let (raw1, _, _) = generate_api_key_and_hash();
        let (raw2, _, _) = generate_api_key_and_hash();
        assert_ne!(raw1, raw2);
    }
}
