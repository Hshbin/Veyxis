use crate::errors::AppError;
use std::fmt;

const SERVICE: &str = "com.veyxis.desktop";
const MASK: &str = "********";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidSecretKeyName;

impl fmt::Display for InvalidSecretKeyName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid Veyxis Keychain item name")
    }
}

impl std::error::Error for InvalidSecretKeyName {}

/// Validates the stable Keychain item names defined by the product contract.
/// This is a pure operation and never opens the operating system Keychain.
pub fn validate_key_name(key: &str) -> Result<(), InvalidSecretKeyName> {
    let fixed = matches!(
        key,
        "cliproxy.management-secret" | "cliproxy.api-key" | "mihomo.controller-secret"
    );
    if fixed || valid_scoped_key(key, "subscription.", ".url") {
        return Ok(());
    }
    if valid_scoped_key(key, "provider.", ".api-key")
        || valid_scoped_key(key, "proxy.", ".password")
    {
        return Ok(());
    }
    Err(InvalidSecretKeyName)
}

/// Produces a display-only representation that never reveals short secrets and
/// exposes at most the final four characters of longer values.
pub fn mask_secret(value: &str) -> String {
    let character_count = value.chars().count();
    if character_count <= 8 {
        return MASK.to_owned();
    }

    let suffix: String = value
        .chars()
        .skip(character_count.saturating_sub(4))
        .collect();
    format!("{MASK}{suffix}")
}

pub fn set_secret(key: &str, value: &str) -> Result<(), AppError> {
    keyring::Entry::new(SERVICE, key)?.set_password(value)?;
    Ok(())
}

pub fn get_secret(key: &str) -> Result<String, AppError> {
    Ok(keyring::Entry::new(SERVICE, key)?.get_password()?)
}

pub fn delete_secret(key: &str) -> Result<(), AppError> {
    keyring::Entry::new(SERVICE, key)?.delete_credential()?;
    Ok(())
}

fn valid_scoped_key(key: &str, prefix: &str, suffix: &str) -> bool {
    let Some(identifier) = key
        .strip_prefix(prefix)
        .and_then(|value| value.strip_suffix(suffix))
    else {
        return false;
    };
    valid_uuid(identifier)
}

fn valid_uuid(value: &str) -> bool {
    if value.len() != 36 {
        return false;
    }

    value.bytes().enumerate().all(|(index, byte)| {
        if matches!(index, 8 | 13 | 18 | 23) {
            byte == b'-'
        } else {
            byte.is_ascii_hexdigit()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{mask_secret, validate_key_name, MASK};

    const UUID: &str = "123e4567-e89b-12d3-a456-426614174000";

    #[test]
    fn accepts_contract_key_names_without_accessing_keychain() {
        for key in [
            "cliproxy.management-secret".to_owned(),
            "cliproxy.api-key".to_owned(),
            "mihomo.controller-secret".to_owned(),
            format!("subscription.{UUID}.url"),
            format!("provider.{UUID}.api-key"),
            format!("proxy.{UUID}.password"),
        ] {
            assert_eq!(validate_key_name(&key), Ok(()), "rejected {key}");
        }
    }

    #[test]
    fn rejects_unscoped_or_malformed_key_names() {
        for key in [
            "api-key",
            "subscription.url",
            "subscription.not-a-uuid.url",
            "provider.123e4567-e89b-12d3-a456-426614174000.token",
            "proxy.123e4567-e89b-12d3-a456-426614174000.password.extra",
            "Provider.123e4567-e89b-12d3-a456-426614174000.api-key",
        ] {
            assert!(validate_key_name(key).is_err(), "accepted {key}");
        }
    }

    #[test]
    fn masks_short_and_empty_secrets_completely() {
        assert_eq!(mask_secret(""), MASK);
        assert_eq!(mask_secret("short"), MASK);
        assert_eq!(mask_secret("12345678"), MASK);
    }

    #[test]
    fn masks_long_secrets_with_only_a_four_character_suffix() {
        let secret = "synthetic-test-secret-1234";
        let masked = mask_secret(secret);

        assert_eq!(masked, "********1234");
        assert!(!masked.contains("private"));
        assert_ne!(masked, secret);
    }

    #[test]
    fn masks_unicode_without_splitting_characters() {
        assert_eq!(mask_secret("秘密凭据一二三四五六"), "********三四五六");
    }
}
