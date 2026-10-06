//! Authoritative gameplay rules — how the simulated world changes over time.
//!
//! This is the single source of truth. Nothing outside this module is allowed
//! to mutate authoritative state directly. See
//! `docs/decisions/0001-simulation-boundary.md`.

pub mod actions;
pub mod needs;
pub mod relationships;
pub mod state;
pub mod time;

use bevy::prelude::*;

use crate::simulation::actions::{ActionBalance, ActionRules};
use crate::simulation::needs::NeedsRules;
use crate::simulation::relationships::{RelationshipRules, Relationships};
use crate::simulation::state::{Population, PopulationConfig};
use crate::simulation::time::GameTime;

/// Owns and advances all authoritative simulation state.
pub struct SimulationPlugin;

impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(state::load_generation_rules())
            .init_resource::<NeedsRules>()
            .init_resource::<GameTime>()
            .init_resource::<PopulationConfig>()
            .init_resource::<Population>()
            .init_resource::<Relationships>()
            .init_resource::<RelationshipRules>()
            .init_resource::<ActionRules>()
            .init_resource::<ActionBalance>()
            .add_systems(Startup, state::spawn_population)
            .add_systems(
                Update,
                (
                    time::advance_game_time,
                    actions::advance_actions,
                    needs::update_needs,
                    relationships::update_relationships,
                )
                    .chain(),
            );
    }
}
