use anyhow::Result;

use ucs_models::Event;

use crate::personal::PersonalService;

use super::{conversion, validation};

pub(super) async fn apply_update(
    service: &PersonalService,
    plugin_id: &str,
    account_id: &str,
    status: i32,
    external_id: Option<String>,
) -> Result<()> {
    let account_id = validation::account_id(account_id)?;
    let status = conversion::account_status(status)?;
    let external_id = validation::external_id(external_id)?;

    let updated = service
        .accounts()
        .apply_plugin_update(plugin_id, account_id, status, external_id)
        .await?;

    if let Some(account) = updated {
        service
            .events()
            .publish_model(Event::AccountUpdated(account))?;
    }

    Ok(())
}
