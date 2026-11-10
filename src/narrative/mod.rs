//! Which authored narrative possibilities become relevant based on sim state and
//! player interest.
//!
//! Narrative reads authoritative state and owns its own bookkeeping (interest
//! and the director). It never mutates simulation state.

pub mod director;
pub mod interest;
pub mod scaffold;
pub mod situation;
pub mod storylet;

use bevy::prelude::*;

use crate::narrative::director::Director;
use crate::narrative::interest::{InterestMap, InterestRules, InterestSignal};

/// A notable narrative occurrence, surfaced to presentation (e.g. event log).
#[derive(Event, Debug, Clone)]
pub struct NarrativeEvent {
    pub text: String,
}

/// Owns narrative bookkeeping and derives story focus from simulation state.
pub struct NarrativePlugin;

impl Plugin for NarrativePlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<NarrativeEvent>()
            .add_event::<InterestSignal>()
            .insert_resource(storylet::load_storylet_templates())
            .insert_resource(scaffold::load_scaffold())
            .init_resource::<InterestMap>()
            .init_resource::<InterestRules>()
            .init_resource::<director::DirectorSettings>()
            .init_resource::<Director>()
            .add_systems(
                Update,
                (
                    // Seeds attach on the first frame after the population
                    // spawns (the query only matches characters without one).
                    storylet::generate_story_seeds,
                    interest::apply_interest_signals,
                    interest::update_interest,
                    director::update_director,
                )
                    .chain()
                    .after(crate::simulation::relationships::update_relationships),
            );
    }
}
