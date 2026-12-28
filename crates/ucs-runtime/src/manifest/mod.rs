mod loader;
mod schema;
mod validation;

pub use loader::{LoadedPlugin, MAX_MANIFEST_SIZE, load_plugin, parse_manifest};

pub use schema::*;

pub use validation::{is_valid_entrypoint, is_valid_plugin_id, validate_manifest};
