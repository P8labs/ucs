pub const API_VERSION: u32 = 1;

pub const SUPPORTED_API_VERSIONS: &[u32] = &[API_VERSION];

pub fn negotiate_api_version(host_versions: &[u32], plugin_versions: &[u32]) -> Option<u32> {
    host_versions
        .iter()
        .copied()
        .filter(|version| *version != 0 && plugin_versions.contains(version))
        .max()
}
