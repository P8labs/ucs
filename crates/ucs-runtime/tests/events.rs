use uuid::Uuid;

use ucs_plugin_protocol::v1::{
    AccountStatus, AccountStatusChanged, PluginEvent, plugin_event::Event,
};

use ucs_runtime::events::{EventBus, RuntimeEvent};

fn sample_event() -> RuntimeEvent {
    RuntimeEvent::new(
        "org.ucs.echo",
        Uuid::new_v4(),
        PluginEvent {
            event: Some(Event::AccountStatusChanged(AccountStatusChanged {
                account_id: Uuid::new_v4().to_string(),

                status: AccountStatus::Connected as i32,

                reason: None,
            })),
        },
    )
}

#[tokio::test]
async fn delivers_event_to_subscriber() {
    let bus = EventBus::default();

    let mut receiver = bus.subscribe();

    let event = sample_event();

    assert_eq!(bus.publish(event.clone()), 1);

    let received = receiver.recv().await.unwrap();

    assert_eq!(received.plugin_id, event.plugin_id,);

    assert_eq!(received.instance_id, event.instance_id,);

    assert_eq!(received.event, event.event,);
}

#[tokio::test]
async fn broadcasts_to_multiple_subscribers() {
    let bus = EventBus::default();

    let mut first = bus.subscribe();
    let mut second = bus.subscribe();

    let event = sample_event();

    assert_eq!(bus.publish(event.clone()), 2);

    assert_eq!(first.recv().await.unwrap().event, event.event,);

    assert_eq!(second.recv().await.unwrap().event, event.event,);
}

#[test]
fn publishing_without_subscribers_is_safe() {
    let bus = EventBus::default();

    assert_eq!(bus.publish(sample_event()), 0,);
}

#[tokio::test]
async fn detects_lagging_subscriber() {
    use tokio::sync::broadcast::error::RecvError;

    let bus = EventBus::new(2);

    let mut receiver = bus.subscribe();

    for _ in 0..5 {
        bus.publish(sample_event());
    }

    assert!(matches!(receiver.recv().await, Err(RecvError::Lagged(3))));

    assert!(receiver.recv().await.is_ok());
}

#[test]
fn tracks_subscriber_count() {
    let bus = EventBus::default();

    assert_eq!(bus.subscriber_count(), 0);

    let first = bus.subscribe();
    let second = bus.subscribe();

    assert_eq!(bus.subscriber_count(), 2);

    drop(first);

    assert_eq!(bus.subscriber_count(), 1);

    drop(second);

    assert_eq!(bus.subscriber_count(), 0);
}

#[tokio::test]
async fn cloned_bus_shares_events() {
    let bus = EventBus::default();

    let cloned = bus.clone();

    let mut receiver = bus.subscribe();

    let event = sample_event();

    cloned.publish(event.clone());

    assert_eq!(receiver.recv().await.unwrap().event, event.event,);
}
