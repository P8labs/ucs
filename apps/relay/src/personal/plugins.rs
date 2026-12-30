use ucs_protocol::personal::PersonalResult;

use super::PersonalService;

pub async fn list(service: &PersonalService) -> PersonalResult {
    #[cfg(target_os = "linux")]
    let plugins = match service.plugins() {
        Some(manager) => {
            let manager = manager.read().await;

            manager.list()
        }

        None => Vec::new(),
    };

    #[cfg(not(target_os = "linux"))]
    let plugins = {
        let _ = service;

        Vec::new()
    };

    PersonalResult::Plugins { plugins }
}
