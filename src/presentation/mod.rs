//! Everything responsible for displaying and interacting with the simulation
//! through Bevy.
//!
//! Presentation never owns simulation state.

pub mod customization;
pub mod debug;
pub mod preview;
pub mod ui;
pub mod world;

use bevy::prelude::*;

use crate::presentation::{debug::DebugPlugin, ui::UiPlugin, world::WorldPlugin};

/// The character currently selected by the player, if any.
///
/// This is presentation-owned UI state; it never affects simulation or narrative.
#[derive(Resource, Debug, Default)]
pub struct SelectedCharacter {
    pub id: Option<u32>,
}

/// The character currently under the cursor, if any.
///
/// Presentation-owned UI state, used to highlight NPCs on hover.
#[derive(Resource, Debug, Default)]
pub struct HoveredCharacter {
    pub id: Option<u32>,
}

/// Registers all presentation-layer plugins.
pub struct PresentationPlugin;

impl Plugin for PresentationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedCharacter>()
            .init_resource::<HoveredCharacter>()
            .insert_resource(crate::characters::appearance::load_appearance_catalog())
            .insert_resource(crate::presentation::customization::load_customization_catalog())
            .add_plugins((WorldPlugin, UiPlugin, DebugPlugin));
    }
}
