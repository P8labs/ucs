use std::time::Duration;

use crate::manifest::{RestartConfig, RestartPolicy};

pub const MAX_BACKOFF_MS: u64 = 300_000;

pub const STABLE_UPTIME: Duration = Duration::from_secs(60);

pub fn should_restart(policy: RestartPolicy, failed: bool) -> bool {
    match policy {
        RestartPolicy::Never => false,

        RestartPolicy::OnFailure => failed,

        RestartPolicy::Always => true,
    }
}

pub fn restart_delay(config: &RestartConfig, attempt: u32) -> Duration {
    let exponent = attempt.saturating_sub(1).min(63);

    let multiplier = 1_u64 << exponent;

    let delay = config
        .backoff_ms
        .saturating_mul(multiplier)
        .min(MAX_BACKOFF_MS);

    Duration::from_millis(delay)
}
