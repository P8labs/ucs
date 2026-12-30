use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use tokio::sync::broadcast;
use ucs_protocol::personal::{PersonalEvent, PersonalEventKind};
use uuid::Uuid;

const EVENT_CAPACITY: usize = 128;

#[derive(Debug, Clone)]
pub struct PersonalEventHub {
    sender: broadcast::Sender<PersonalEvent>,
}

impl PersonalEventHub {
    pub fn new() -> Self {
        let (sender, _) = broadcast::channel(EVENT_CAPACITY);

        Self { sender }
    }

    pub(super) fn subscribe(&self) -> broadcast::Receiver<PersonalEvent> {
        self.sender.subscribe()
    }

    pub fn publish_model(&self, event: ucs_models::Event) -> Result<usize> {
        self.publish(PersonalEventKind::Model(Box::new(event)))
    }
    pub fn publish(&self, kind: PersonalEventKind) -> Result<usize> {
        let event = create_event(kind)?;

        match self.sender.send(event) {
            Ok(receivers) => Ok(receivers),

            // No subscribed clients.
            Err(_) => Ok(0),
        }
    }
}

impl Default for PersonalEventHub {
    fn default() -> Self {
        Self::new()
    }
}

pub(super) fn create_event(kind: PersonalEventKind) -> Result<PersonalEvent> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("Invalid system clock")?
        .as_millis();

    Ok(PersonalEvent {
        event_id: Uuid::new_v4(),
        timestamp: i64::try_from(timestamp)?,
        event: kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unified_model_event_is_delivered() {
        let hub = PersonalEventHub::new();

        let mut receiver = hub.subscribe();

        hub.publish_model(ucs_models::Event::PluginStatusChanged {
            plugin_id: "org.ucs.echo".to_owned(),
            running: true,
        })
        .unwrap();

        let event = receiver.recv().await.unwrap();

        match event.event {
            PersonalEventKind::Model(model) => {
                assert!(matches!(
                    *model,
                    ucs_models::Event::PluginStatusChanged {
                        plugin_id,
                        running: true,
                    } if plugin_id == "org.ucs.echo"
                ));
            }

            other => {
                panic!("Unexpected event: {other:?}");
            }
        }
    }

    #[test]
    fn publishing_without_subscribers_is_safe() {
        let hub = PersonalEventHub::new();

        let receivers = hub.publish(PersonalEventKind::ResyncRequired).unwrap();

        assert_eq!(receivers, 0);
    }

    #[tokio::test]
    async fn subscribers_receive_published_events() {
        let hub = PersonalEventHub::new();

        let mut receiver = hub.subscribe();

        assert_eq!(hub.publish(PersonalEventKind::ResyncRequired).unwrap(), 1,);

        let event = receiver.recv().await.unwrap();

        assert!(!event.event_id.is_nil());
        assert!(event.timestamp > 0);

        assert!(matches!(event.event, PersonalEventKind::ResyncRequired));
    }

    #[tokio::test]
    async fn cloned_hubs_share_event_stream() {
        let hub = PersonalEventHub::new();

        let cloned = hub.clone();

        let mut receiver = hub.subscribe();

        cloned.publish(PersonalEventKind::ResyncRequired).unwrap();

        assert!(receiver.recv().await.is_ok());
    }

    #[test]
    fn events_are_not_replayed_to_new_subscribers() {
        let hub = PersonalEventHub::new();

        hub.publish(PersonalEventKind::ResyncRequired).unwrap();

        let mut receiver = hub.subscribe();

        assert!(matches!(
            receiver.try_recv(),
            Err(broadcast::error::TryRecvError::Empty)
        ));
    }
}
