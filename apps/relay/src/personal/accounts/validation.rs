use super::error::{AccountError, AccountResult};

const MAX_PLUGIN_ID_SIZE: usize = 253;
const MAX_DISPLAY_NAME_SIZE: usize = 128;

pub(super) fn validate_plugin_id(plugin_id: &str) -> AccountResult<()> {
    if plugin_id.is_empty() || plugin_id.len() > MAX_PLUGIN_ID_SIZE {
        return Err(AccountError::InvalidPluginId);
    }

    for label in plugin_id.split('.') {
        if label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-') {
            return Err(AccountError::InvalidPluginId);
        }

        if !label
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            return Err(AccountError::InvalidPluginId);
        }
    }

    Ok(())
}

pub(super) fn normalize_display_name(name: &str) -> AccountResult<String> {
    if name.chars().any(char::is_control) {
        return Err(AccountError::InvalidDisplayName);
    }

    let name = name.trim();

    if name.is_empty() || name.len() > MAX_DISPLAY_NAME_SIZE {
        return Err(AccountError::InvalidDisplayName);
    }

    Ok(name.to_owned())
}
