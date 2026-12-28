use std::time::Duration;

use tokio::sync::mpsc;

use tonic::Status;

use ucs_plugin_protocol::v1::{
    HealthRequest, HealthResponse, HostCommand, HostEnvelope, PluginResponse, ShutdownResponse,
    host_command::Command, host_envelope, plugin_response::Response,
};

use ucs_runtime::{RuntimeError, dispatcher::CommandDispatcher};

type OutboundReceiver = mpsc::Receiver<Result<HostEnvelope, Status>>;

fn setup(capacity: usize, timeout: Duration) -> (CommandDispatcher, OutboundReceiver) {
    let (tx, rx) = mpsc::channel(8);

    let dispatcher = CommandDispatcher::new(tx, capacity, timeout);

    (dispatcher, rx)
}

async fn receive_command(rx: &mut OutboundReceiver) -> HostCommand {
    let envelope = tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let Some(host_envelope::Payload::Command(command)) = envelope.payload else {
        panic!("Expected host command");
    };

    command
}

fn health_response(correlation_id: String, uptime: u64) -> PluginResponse {
    PluginResponse {
        correlation_id,

        response: Some(Response::Health(HealthResponse {
            healthy: true,
            uptime_seconds: uptime,
            detail: String::new(),
        })),
    }
}

fn spawn_health(
    dispatcher: &CommandDispatcher,
) -> tokio::task::JoinHandle<Result<Response, RuntimeError>> {
    let dispatcher = dispatcher.clone();

    tokio::spawn(async move {
        dispatcher
            .send_command(Command::Health(HealthRequest {}))
            .await
    })
}

#[tokio::test]
async fn successful_command() {
    let (dispatcher, mut rx) = setup(32, Duration::from_secs(5));

    let task = spawn_health(&dispatcher);

    let command = receive_command(&mut rx).await;

    assert_eq!(dispatcher.pending_count(), 1);

    assert!(
        dispatcher
            .handle_response(health_response(command.correlation_id, 100,),)
            .unwrap()
    );

    let response = task.await.unwrap().unwrap();

    assert!(matches!(response, Response::Health(_)));

    assert_eq!(dispatcher.pending_count(), 0);
}

#[tokio::test]
async fn out_of_order_responses() {
    let (dispatcher, mut rx) = setup(32, Duration::from_secs(5));

    let first = spawn_health(&dispatcher);

    let first_command = receive_command(&mut rx).await;

    let second = spawn_health(&dispatcher);

    let second_command = receive_command(&mut rx).await;

    dispatcher
        .handle_response(health_response(second_command.correlation_id, 200))
        .unwrap();

    dispatcher
        .handle_response(health_response(first_command.correlation_id, 100))
        .unwrap();

    let first = first.await.unwrap().unwrap();

    let second = second.await.unwrap().unwrap();

    let Response::Health(first) = first else {
        panic!("Expected health response");
    };

    let Response::Health(second) = second else {
        panic!("Expected health response");
    };

    assert_eq!(first.uptime_seconds, 100);
    assert_eq!(second.uptime_seconds, 200);

    assert_eq!(dispatcher.pending_count(), 0);
}

#[tokio::test]
async fn command_times_out() {
    let (dispatcher, mut rx) = setup(32, Duration::from_millis(100));

    let task = spawn_health(&dispatcher);

    let command = receive_command(&mut rx).await;

    let result = task.await.unwrap();

    assert!(matches!(result, Err(RuntimeError::CommandTimeout)));

    assert_eq!(dispatcher.pending_count(), 0);

    // Late response must be ignored.
    assert!(
        !dispatcher
            .handle_response(health_response(command.correlation_id, 100,),)
            .unwrap()
    );
}

#[tokio::test]
async fn rejects_incorrect_response_type() {
    let (dispatcher, mut rx) = setup(32, Duration::from_secs(5));

    let task = spawn_health(&dispatcher);

    let command = receive_command(&mut rx).await;

    let result = dispatcher.handle_response(PluginResponse {
        correlation_id: command.correlation_id,

        response: Some(Response::Shutdown(ShutdownResponse { accepted: true })),
    });

    assert!(matches!(result, Err(RuntimeError::UnexpectedResponse)));

    assert!(matches!(
        task.await.unwrap(),
        Err(RuntimeError::UnexpectedResponse)
    ));
}

#[tokio::test]
async fn enforces_pending_limit() {
    let (dispatcher, mut rx) = setup(1, Duration::from_secs(5));

    let first = spawn_health(&dispatcher);

    let command = receive_command(&mut rx).await;

    let result = dispatcher
        .send_command(Command::Health(HealthRequest {}))
        .await;

    assert!(matches!(result, Err(RuntimeError::TooManyPendingCommands)));

    dispatcher
        .handle_response(health_response(command.correlation_id, 100))
        .unwrap();

    first.await.unwrap().unwrap();
}

#[tokio::test]
async fn disconnect_fails_pending_commands() {
    let (dispatcher, mut rx) = setup(32, Duration::from_secs(5));

    let task = spawn_health(&dispatcher);

    receive_command(&mut rx).await;

    dispatcher.disconnect();

    assert!(matches!(
        task.await.unwrap(),
        Err(RuntimeError::Disconnected)
    ));

    assert_eq!(dispatcher.pending_count(), 0);

    let result = dispatcher
        .send_command(Command::Health(HealthRequest {}))
        .await;

    assert!(matches!(result, Err(RuntimeError::Disconnected)));
}

#[tokio::test]
async fn cancelled_command_is_removed() {
    let (dispatcher, mut rx) = setup(32, Duration::from_secs(5));

    let task = spawn_health(&dispatcher);

    receive_command(&mut rx).await;

    assert_eq!(dispatcher.pending_count(), 1);

    task.abort();

    assert!(task.await.unwrap_err().is_cancelled());

    assert_eq!(dispatcher.pending_count(), 0);
}
