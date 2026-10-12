//! Authoritative world state: the character population.

use bevy::prelude::*;
use rand::Rng;

use crate::characters::generation::{generate_population, GenerationRules, GENERATION_DATA_DIR};
use crate::characters::traits::{CharacterTraits, TRAITS_DATA_DIR};
use crate::simulation::actions::CurrentAction;
use crate::simulation::location::{LocationRegistry, LOCATION_DATA_DIR};
use crate::simulation::movement::Position;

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
/// hard-coded fallback content. `traits` supplies the valid mood/goal sets.
pub fn load_generation_rules(traits: &CharacterTraits) -> GenerationRules {
    GenerationRules::load_from_dir(GENERATION_DATA_DIR, traits)
        .unwrap_or_else(|err| panic!("failed to load generation data: {err}"))
}

/// Loads the data-driven character trait tables from disk.
///
/// A load failure is fatal and reported with a clear message; there is no
/// hard-coded fallback content.
pub fn load_character_traits() -> CharacterTraits {
    CharacterTraits::load_from_dir(TRAITS_DATA_DIR)
        .unwrap_or_else(|err| panic!("failed to load character traits: {err}"))
}

/// Loads the data-driven town location registry from disk.
///
/// A load failure is fatal and reported with a clear message; there is no
/// hard-coded fallback content.
pub fn load_location_registry() -> LocationRegistry {
    LocationRegistry::load_from_dir(LOCATION_DATA_DIR)
        .unwrap_or_else(|err| panic!("failed to load location data: {err}"))
}

/// Spawns the authoritative character population at startup.
///
/// NPCs are placed at town-location spawn points; the player starts in the
/// middle of the street. Presentation attaches visuals to these entities
/// afterwards; it never creates or owns character state itself.
pub fn spawn_population(
    mut commands: Commands,
    config: Res<PopulationConfig>,
    rules: Res<GenerationRules>,
    traits: Res<CharacterTraits>,
    locations: Res<LocationRegistry>,
    mut population: ResMut<Population>,
) {
    let mut rng = rand::thread_rng();
    population.ids.clear();

    let location_spawns: Vec<Position> = locations
        .all()
        .iter()
        .map(|location| Position::new(location.spawn.x, location.spawn.y, location.spawn.z))
        .collect();

    for (index, character) in
        generate_population(config.total_characters, &mut rng, &rules, &traits)
            .into_iter()
            .enumerate()
    {
        population.ids.push(character.id);
        let position = if character.id == 0 {
            // The player starts on Main Street by the camera.
            Position::new(0.0, 0.0, 12.0)
        } else if let Some(spawn) = location_spawns.get((index - 1) % location_spawns.len().max(1))
        {
            let jitter = Position::new(
                rng.gen_range(-2.0..2.0),
                0.0,
                rng.gen_range(-2.0..2.0),
            );
            Position::new(spawn.x + jitter.x, spawn.y, spawn.z + jitter.z)
        } else {
            Position::new(0.0, 0.0, 12.0)
        };
        commands.spawn((character, CurrentAction::default(), position));
    }
}
