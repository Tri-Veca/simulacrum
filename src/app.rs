//! Application-level configuration and plugin registration.
//!
//! This module assembles the major plugins. It intentionally contains no
//! gameplay logic.

use bevy::prelude::*;

use crate::dialogue::DialoguePlugin;
use crate::infrastructure::persistence::PersistencePlugin;
use crate::narrative::NarrativePlugin;
use crate::presentation::PresentationPlugin;
use crate::simulation::SimulationPlugin;

/// Top-level plugin that wires the game together.
pub struct SimulacrumPlugin;

impl Plugin for SimulacrumPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            SimulationPlugin,
            NarrativePlugin,
            DialoguePlugin,
            PersistencePlugin,
            PresentationPlugin,
        ));
    }
}
