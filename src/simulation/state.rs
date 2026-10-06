//! Authoritative world state: the character population.

use bevy::prelude::*;

use crate::characters::generation::{generate_population, GenerationRules, GENERATION_DATA_DIR};
use crate::simulation::actions::CurrentAction;

/// Configuration for the initial character population.
#[derive(Resource, Debug, Clone)]
pub struct PopulationConfig {
    /// Total characters to spawn, including the player.
    pub total_characters: usize,
}

impl Default for PopulationConfig {
    fn default() -> Self {
        Self {
            total_characters: 8,
        }
    }
}

/// The set of character ids currently alive in the simulation.
#[derive(Resource, Debug, Default, Clone)]
pub struct Population {
    pub ids: Vec<u32>,
}

/// Loads the data-driven generation rules from disk.
///
/// A load failure is fatal and reported with a clear message; there is no
/// hard-coded fallback content.
pub fn load_generation_rules() -> GenerationRules {
    GenerationRules::load_from_dir(GENERATION_DATA_DIR)
        .unwrap_or_else(|err| panic!("failed to load generation data: {err}"))
}

/// Spawns the authoritative character population at startup.
///
/// Presentation attaches visuals to these entities afterwards; it never creates
/// or owns character state itself.
pub fn spawn_population(
    mut commands: Commands,
    config: Res<PopulationConfig>,
    rules: Res<GenerationRules>,
    mut population: ResMut<Population>,
) {
    let mut rng = rand::thread_rng();
    population.ids.clear();

    for character in generate_population(config.total_characters, &mut rng, &rules) {
        population.ids.push(character.id);
        commands.spawn((character, CurrentAction::default()));
    }
}
