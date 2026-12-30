use anyhow::Result;
use tokio::sync::broadcast;

use ucs_protocol::personal::{PersonalEvent, PersonalEventKind};

use super::events::{PersonalEventHub, create_event};

#[derive(Debug, Default)]
pub struct PersonalSubscription {
    receiver: Option<broadcast::Receiver<PersonalEvent>>,
}

impl PersonalSubscription {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_subscribed(&self) -> bool {
        self.receiver.is_some()
    }

    pub fn subscribe(&mut self, hub: &PersonalEventHub) {
        if self.receiver.is_none() {
            self.receiver = Some(hub.subscribe());
        }
    }

    pub fn unsubscribe(&mut self) {
        self.receiver = None;
    }

    pub async fn recv(&mut self) -> Result<PersonalEvent> {
        let Some(receiver) = self.receiver.as_mut() else {
            return std::future::pending::<Result<PersonalEvent>>().await;
        };

        match receiver.recv().await {
            Ok(event) => Ok(event),

            Err(broadcast::error::RecvError::Lagged(skipped)) => {
                tracing::warn!(skipped, "Personal event subscriber lagged");

                // Discard the remaining buffered events.
                // The client must refresh its state.
                self.unsubscribe();

                create_event(PersonalEventKind::ResyncRequired)
            }

            Err(broadcast::error::RecvError::Closed) => {
                self.unsubscribe();

                anyhow::bail!("Personal event hub closed");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::time::Duration;
    use tokio::time::timeout;

    #[test]
    fn new_subscription_is_inactive() {
        let subscription = PersonalSubscription::new();

        assert!(!subscription.is_subscribed());
    }

    #[tokio::test]
    async fn subscribed_client_receives_event() {
        let hub = PersonalEventHub::new();

        let mut subscription = PersonalSubscription::new();

        subscription.subscribe(&hub);

        hub.publish(PersonalEventKind::ResyncRequired).unwrap();

        let event = timeout(Duration::from_secs(1), subscription.recv())
            .await
            .unwrap()
            .unwrap();

        assert!(matches!(event.event, PersonalEventKind::ResyncRequired));
    }

    #[test]
    fn repeated_subscription_is_idempotent() {
        let hub = PersonalEventHub::new();

        let mut subscription = PersonalSubscription::new();

        subscription.subscribe(&hub);
        subscription.subscribe(&hub);

        let receivers = hub.publish(PersonalEventKind::ResyncRequired).unwrap();

        assert_eq!(receivers, 1);
    }

    #[test]
    fn unsubscribe_removes_receiver() {
        let hub = PersonalEventHub::new();

        let mut subscription = PersonalSubscription::new();

        subscription.subscribe(&hub);
        subscription.unsubscribe();

        assert!(!subscription.is_subscribed());

        assert_eq!(hub.publish(PersonalEventKind::ResyncRequired).unwrap(), 0,);
    }

    #[test]
    fn dropped_subscription_removes_receiver() {
        let hub = PersonalEventHub::new();

        {
            let mut subscription = PersonalSubscription::new();

            subscription.subscribe(&hub);
        }

        assert_eq!(hub.publish(PersonalEventKind::ResyncRequired).unwrap(), 0,);
    }

    #[tokio::test]
    async fn lagged_subscription_requires_resync() {
        let hub = PersonalEventHub::new();

        let mut subscription = PersonalSubscription::new();

        subscription.subscribe(&hub);

        for _ in 0..512 {
            hub.publish(PersonalEventKind::ResyncRequired).unwrap();
        }

        let event = subscription.recv().await.unwrap();

        assert!(matches!(event.event, PersonalEventKind::ResyncRequired));

        assert!(!subscription.is_subscribed());
    }
}
