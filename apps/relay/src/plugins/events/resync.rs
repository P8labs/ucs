use ucs_protocol::personal::PersonalEventKind;

use crate::personal::PersonalService;

pub(super) fn notify(service: &PersonalService) {
    if let Err(error) = service.events().publish(PersonalEventKind::ResyncRequired) {
        tracing::warn!(
            %error,
            "Failed to publish resynchronization notification"
        );
    }
}
