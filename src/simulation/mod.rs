//! Authoritative gameplay rules — how the simulated world changes over time.
//!
//! This is the single source of truth. Nothing outside this module is allowed
//! to mutate authoritative state directly. See
//! `docs/decisions/0001-simulation-boundary.md`.

pub mod actions;
pub mod location;
pub mod movement;
pub mod needs;
pub mod relationships;
pub mod state;
pub mod time;

use bevy::prelude::*;

use crate::simulation::actions::{ActionBalance, ActionRules};
use crate::simulation::movement::{LocationArrived, PathToLocation};
use crate::simulation::needs::NeedsRules;
use crate::simulation::relationships::{RelationshipRules, Relationships};
use crate::simulation::state::{
    load_character_traits, load_generation_rules, load_location_registry, Population,
    PopulationConfig,
};
use crate::simulation::time::GameTime;

/// Owns and advances all authoritative simulation state.
pub struct SimulationPlugin;

impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        let traits = load_character_traits();
        app.insert_resource(traits.clone())
            .insert_resource(load_generation_rules(&traits))
            .insert_resource(load_location_registry())
            .init_resource::<NeedsRules>()
            .init_resource::<GameTime>()
            .init_resource::<PopulationConfig>()
            .init_resource::<Population>()
            .init_resource::<Relationships>()
            .init_resource::<RelationshipRules>()
            .init_resource::<ActionRules>()
            .init_resource::<ActionBalance>()
            .add_event::<PathToLocation>()
            .add_event::<LocationArrived>()
            .add_systems(Startup, state::spawn_population)
            .add_systems(
                Update,
                (
                    time::advance_game_time,
                    movement::apply_path_requests,
                    movement::advance_movement,
                    actions::advance_actions,
                    needs::update_needs,
                    relationships::update_relationships,
                )
                    .chain(),
            );
    }
}
