use tokio::{sync::watch, task::JoinSet};

use uuid::Uuid;

use ucs_models::Event;

use ucs_runtime::connection::PluginConnectionService;

use crate::personal::PersonalService;

pub async fn run(service: PersonalService) {
    let Some(plugins) = service.plugins() else {
        return;
    };

    let subscriptions = {
        let manager = plugins.read().await;

        manager
            .plugin_ids()
            .into_iter()
            .filter_map(|plugin_id| match manager.subscribe_connection(&plugin_id) {
                Ok(receiver) => Some((plugin_id, receiver)),

                Err(error) => {
                    tracing::error!(
                        %plugin_id,
                        %error,
                        "Plugin subscription failed"
                    );

                    None
                }
            })
            .collect::<Vec<_>>()
    };

    let mut tasks = JoinSet::new();

    for (plugin_id, receiver) in subscriptions {
        let service = service.clone();

        tasks.spawn(async move {
            monitor_plugin(service, plugin_id, receiver).await;
        });
    }

    while let Some(result) = tasks.join_next().await {
        if let Err(error) = result {
            tracing::error!(
                %error,
                "Plugin monitor task failed"
            );
        }
    }
}

async fn monitor_plugin(
    service: PersonalService,
    plugin_id: String,
    mut receiver: watch::Receiver<Option<PluginConnectionService>>,
) {
    let mut previous: Option<Uuid> = None;
    let mut initialized = false;

    loop {
        let current = {
            let connection = receiver.borrow_and_update();

            connection
                .as_ref()
                .map(|connection| connection.instance_id())
        };

        if !initialized || previous != current {
            if previous.is_some() {
                invalidate_accounts(&service, &plugin_id).await;

                publish_plugin_status(&service, &plugin_id, false);
            }

            if let Some(instance_id) = current {
                publish_plugin_status(&service, &plugin_id, true);

                service
                    .recover_plugin_accounts(&plugin_id, instance_id)
                    .await;
            } else if !initialized {
                invalidate_accounts(&service, &plugin_id).await;

                publish_plugin_status(&service, &plugin_id, false);
            }

            previous = current;
            initialized = true;
        }

        if receiver.changed().await.is_err() {
            invalidate_accounts(&service, &plugin_id).await;

            publish_plugin_status(&service, &plugin_id, false);

            break;
        }
    }
}

async fn invalidate_accounts(service: &PersonalService, plugin_id: &str) {
    let accounts = service.accounts().invalidate_plugin(plugin_id).await;

    for account in accounts {
        if let Err(error) = service
            .events()
            .publish_model(Event::AccountUpdated(account))
        {
            tracing::warn!(
                %plugin_id,
                %error,
                "Failed to publish account invalidation"
            );
        }
    }
}

fn publish_plugin_status(service: &PersonalService, plugin_id: &str, running: bool) {
    if let Err(error) = service.events().publish_model(Event::PluginStatusChanged {
        plugin_id: plugin_id.to_owned(),
        running,
    }) {
        tracing::warn!(
            %plugin_id,
            %error,
            "Failed to publish plugin status"
        );
    }
}
