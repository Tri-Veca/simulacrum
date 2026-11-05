//! Debug tooling: an on-screen narrative event log and dev placement toggle.

pub mod event_log;
pub mod inspector;

use bevy::prelude::*;

/// Whether the developer overlays (bean counts, narrative events, harness state)
/// are shown. Toggled by the HUD's DEV button; overlays stay hidden by default.
#[derive(Resource, Debug, Default, Clone)]
pub struct DevMode(pub bool);

/// Registers the debug overlays.
pub struct DebugPlugin;

impl Plugin for DebugPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DevMode>()
            .init_resource::<event_log::EventLog>()
            .add_systems(Startup, event_log::setup_event_log)
            .add_systems(
                Update,
                (event_log::record_events, event_log::render_event_log).chain(),
            );

        #[cfg(debug_assertions)]
        app.add_systems(Startup, inspector::setup_placement_indicator)
            .add_systems(
                Update,
                (
                    inspector::dev_harness_keys,
                    inspector::render_placement_indicator,
                ),
            );
    }
}
