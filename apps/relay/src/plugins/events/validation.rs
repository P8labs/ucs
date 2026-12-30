use anyhow::{Result, ensure};
use uuid::Uuid;

pub(super) fn account_id(value: &str) -> Result<Uuid> {
    let id = Uuid::parse_str(value)?;

    ensure!(!id.is_nil(), "Invalid account identifier");

    Ok(id)
}

pub(super) fn external_id(value: Option<String>) -> Result<Option<String>> {
    if let Some(value) = &value {
        ensure!(
            !value.is_empty() && value.len() <= 1024,
            "Invalid external account identifier"
        );

        ensure!(
            !value.chars().any(char::is_control),
            "Invalid external account identifier"
        );
    }

    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_account_id() {
        let id = Uuid::new_v4();

        assert_eq!(account_id(&id.to_string()).unwrap(), id);
    }

    #[test]
    fn rejects_nil_account_id() {
        assert!(account_id(&Uuid::nil().to_string()).is_err());
    }

    #[test]
    fn rejects_invalid_account_id() {
        assert!(account_id("invalid").is_err());
    }

    #[test]
    fn rejects_empty_external_id() {
        assert!(external_id(Some(String::new())).is_err());
    }

    #[test]
    fn rejects_control_characters() {
        assert!(external_id(Some("abc\n123".into())).is_err());
    }

    #[test]
    fn accepts_missing_external_id() {
        assert_eq!(external_id(None).unwrap(), None);
    }

    #[test]
    fn accepts_valid_external_id() {
        assert_eq!(
            external_id(Some("123456@example.com".into())).unwrap(),
            Some("123456@example.com".into())
        );
    }
}
