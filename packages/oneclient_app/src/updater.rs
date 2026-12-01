//! The self-updater is disabled.
//!
//! Rustcraft is distributed as a plain executable with no signed release feed
//! of its own, so the launcher never checks for, downloads, offers or installs
//! updates. The entry points are kept as no-ops so the startup path and the
//! debug page do not need to know that.
//!
//! If self-updating is ever restored, the previous implementation lived here:
//! it checked `UPDATER_ENDPOINT` with `cargo-packager-updater`, asked the user
//! with an `update.install` prompt and replaced the executable in place.

use oneclient_events::EventBus;

/// The choice an update prompt offered. Nothing sends such a prompt any more;
/// the constant stays so the prompt overlays keep compiling.
pub const UPDATE_CHOICE_INSTALL: &str = "update.install";

/// No-op: Rustcraft never checks for updates.
pub fn spawn_update_check(_auto_install: bool, _events: EventBus) {
    tracing::debug!("self-updater is disabled; not checking for updates");
}

/// Debug-only no-op: the simulated update flow is gone with the updater.
pub fn spawn_simulated_update() {
    tracing::debug!("self-updater is disabled; ignoring simulated update");
}

/// Debug-only no-op: the manual-update toast is gone with the updater.
pub fn simulate_manual_update_toast() {
    tracing::debug!("self-updater is disabled; ignoring simulated update toast");
}
