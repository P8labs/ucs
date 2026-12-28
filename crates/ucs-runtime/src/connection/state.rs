#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    AwaitingHello,
    Initializing,
    AwaitingReady,
    Ready,
    Disconnected,
}
