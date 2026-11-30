mod launcher;

pub mod data_dir;

pub use launcher::{LaunchBehaviour, LauncherSettings, ViewLayout, ViewState};
pub use oneclient_cluster::{
    GameSettingsProfile, PackageUpdateMode, ProfileUpdate, SettingsOsExtra,
};
pub use oneclient_common::Resolution;

pub mod store;

/// Low-performance mode keeps only a handful of downloads in flight so a 4 GB
/// machine is not starved by the launcher's own network work.
pub const LOW_PERFORMANCE_CONCURRENCY: usize = 4;

/// Pushed down by the composition layer on every settings change so the HTTP
/// client never reaches back into global settings (and thus into its own owner)
#[must_use]
pub fn net_config(settings: &LauncherSettings) -> oneclient_net::NetConfig {
    oneclient_net::NetConfig {
        nightly_bundles: settings.nightly_bundles,
        max_inflight_requests: if settings.low_performance_mode {
            LOW_PERFORMANCE_CONCURRENCY
        } else {
            settings.max_concurrent_requests.max(1)
        },
        ..oneclient_net::NetConfig::default().with_overrides(
            settings.curseforge_api_key.as_deref(),
            settings.modrinth_api_key.as_deref(),
            settings.custom_api_endpoint.as_deref(),
            settings.custom_meta_url_base.as_deref(),
            settings.custom_plus_endpoint.as_deref(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_performance_mode_caps_downloads_at_four() {
        let mut settings = LauncherSettings::default();
        assert!(settings.low_performance_mode);
        assert_eq!(
            net_config(&settings).max_inflight_requests,
            LOW_PERFORMANCE_CONCURRENCY
        );
        assert_eq!(net_config(&settings).max_inflight_requests, 4);

        settings.low_performance_mode = false;
        settings.max_concurrent_requests = 32;
        assert_eq!(net_config(&settings).max_inflight_requests, 32);
    }
}
