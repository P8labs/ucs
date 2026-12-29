use anyhow::{Result, bail, ensure};

use uuid::Uuid;

use ucs_plugin_protocol::v1::{
    AccountOperationResponse, ConnectAccountRequest, DisconnectAccountRequest,
    RemoveAccountRequest, RestoreAccountRequest, host_command::Command, plugin_response::Response,
};

use crate::host::DevHost;

#[derive(Default)]
pub struct AccountSession {
    account_id: Option<Uuid>,
}

impl AccountSession {
    pub async fn connect(&mut self, host: &DevHost, display_name: &str) -> Result<()> {
        ensure!(self.account_id.is_none(), "An account already exists");

        let id = Uuid::new_v4();

        let response = host
            .connection()?
            .send_command(Command::ConnectAccount(ConnectAccountRequest {
                account_id: id.to_string(),
                display_name: display_name.into(),
            }))
            .await?;

        let Response::ConnectAccount(response) = response else {
            bail!("Unexpected connect response");
        };

        verify_response(id, response)?;

        self.account_id = Some(id);

        println!("Account accepted: {id}");

        Ok(())
    }

    pub fn show(&self) {
        match self.account_id {
            Some(id) => println!("Account ID: {id}"),
            None => println!("No account configured"),
        }
    }

    pub fn clear(&mut self) {
        self.account_id = None;
    }

    pub fn id(&self) -> Result<Uuid> {
        self.account_id
            .ok_or_else(|| anyhow::anyhow!("No account configured"))
    }
}

impl AccountSession {
    pub async fn restore(&self, host: &DevHost) -> Result<()> {
        let id = self.id()?;

        let response = host
            .connection()?
            .send_command(Command::RestoreAccount(RestoreAccountRequest {
                account_id: id.to_string(),
            }))
            .await?;

        let Response::RestoreAccount(response) = response else {
            bail!("Unexpected restore response");
        };

        verify_response(id, response)?;

        println!("Restore accepted");

        Ok(())
    }

    pub async fn disconnect(&self, host: &DevHost) -> Result<()> {
        let id = self.id()?;

        let response = host
            .connection()?
            .send_command(Command::DisconnectAccount(DisconnectAccountRequest {
                account_id: id.to_string(),
            }))
            .await?;

        let Response::DisconnectAccount(response) = response else {
            bail!("Unexpected disconnect response");
        };

        verify_response(id, response)?;

        println!("Disconnect accepted");

        Ok(())
    }

    pub async fn remove(&mut self, host: &DevHost) -> Result<()> {
        let id = self.id()?;

        let response = host
            .connection()?
            .send_command(Command::RemoveAccount(RemoveAccountRequest {
                account_id: id.to_string(),
            }))
            .await?;

        let Response::RemoveAccount(response) = response else {
            bail!("Unexpected remove response");
        };

        verify_response(id, response)?;

        self.clear();

        println!("Account removed");

        Ok(())
    }
}

fn verify_response(expected_id: Uuid, response: AccountOperationResponse) -> Result<()> {
    ensure!(
        response.account_id == expected_id.to_string(),
        "Account response ID mismatch"
    );

    ensure!(
        response.accepted,
        "{}",
        response
            .error_message
            .as_deref()
            .unwrap_or("Account operation rejected")
    );

    Ok(())
}
