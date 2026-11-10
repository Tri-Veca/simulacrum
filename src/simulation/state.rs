//! Authoritative world state: the character population.

use bevy::prelude::*;
use rand::Rng;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::characters::character::Character;
use crate::characters::creation::{CharacterConfig, GameMode};
use crate::characters::generation::{
    generate_population_with, GenerationRules, GENERATION_DATA_DIR,
};
use crate::characters::traits::{CharacterTraits, TRAITS_DATA_DIR};
use crate::simulation::actions::CurrentAction;
use crate::simulation::location::{LocationRegistry, LOCATION_DATA_DIR};
use crate::simulation::movement::Position;
use crate::simulation::region::{Region, RegionRegistry, REGION_DATA_DIR};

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

/// Set when a loaded world has already spawned its population, so the normal
/// `OnEnter(Playing)` spawner does not generate a second one.
#[derive(Resource, Debug, Default)]
pub struct SkipPopulationSpawn(pub bool);

/// The player's authored creation choices.
///
/// Inserted by the creator UI when the player confirms. When absent, the
/// simulation falls back to a balanced default config, preserving the
/// pre-creator behaviour.
#[derive(Resource, Debug, Clone)]
pub struct PlayerCreation(pub CharacterConfig);

/// Stable identity for the live world, created when the player confirms.
///
/// The id is filesystem-safe and the seed is the determinism root for quests
/// and wording; both are persisted in the save header.
#[derive(Resource, Debug, Clone)]
pub struct WorldIdentity {
    pub id: String,
    pub name: String,
    pub seed: u64,
    pub region_id: String,
    pub mode: GameMode,
    /// Unix seconds when the world was created.
    pub created_at: u64,
}

impl WorldIdentity {
    /// Builds a fresh identity from the confirmed player config.
    pub fn from_config(config: &CharacterConfig) -> Self {
        let name = if config.name.trim().is_empty() {
            "Unnamed".to_string()
        } else {
            config.name.trim().to_string()
        };
        let id = format!("{}-{}", slugify(&name), unix_millis());
        Self {
            seed: seed_from(&id),
            id,
            name,
            region_id: config.region_id.clone(),
            mode: config.mode,
            created_at: unix_seconds(),
        }
    }
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0)
}

/// Lowercase, dash-separated, filesystem-safe slug.
fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        "world".to_string()
    } else {
        slug
    }
}

fn seed_from(id: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    hasher.finish()
}

/// Lifecycle phase of the world: the player picks from the main menu, authors a
/// character, then the simulation runs.
///
/// The phase is authoritative: presentation may request a transition, but only
/// the simulation changes it.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GamePhase {
    /// The title screen, shown at launch.
    #[default]
    MainMenu,
    /// The list of created world instances.
    Worlds,
    /// Choosing a region for a new world.
    CreateWorld,
    /// Choosing a game mode for a new world.
    ModeSelect,
    /// Before the world starts: the player is in the character creator.
    CharacterCreation,
    /// The world is live and the simulation advances.
    Playing,
}

/// A request from the creator UI to begin the game with a created character.
///
/// This is the presentation layer's only way to start the world; the simulation
/// validates the config and owns the resulting state (ADR 0001).
#[derive(Event, Debug, Clone)]
pub struct PlayerConfirmed(pub CharacterConfig);

/// Consumes a confirmation: stores the player's config and starts the world.
///
/// An invalid config is ignored rather than trusted; the creator prevents these.
pub fn handle_player_confirmed(
    mut commands: Commands,
    mut confirmations: EventReader<PlayerConfirmed>,
    mut next: ResMut<NextState<GamePhase>>,
) {
    for PlayerConfirmed(config) in confirmations.read() {
        if config.validate().is_err() {
            continue;
        }
        commands.insert_resource(WorldIdentity::from_config(config));
        commands.insert_resource(PlayerCreation(config.clone()));
        next.set(GamePhase::Playing);
    }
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

/// Loads the data-driven region registry from disk.
///
/// A load failure is fatal and reported with a clear message; there is no
/// hard-coded fallback content.
pub fn load_region_registry() -> RegionRegistry {
    RegionRegistry::load_from_dir(REGION_DATA_DIR)
        .unwrap_or_else(|err| panic!("failed to load region data: {err}"))
}

/// Resolves the region a config names, falling back to the default region.
///
/// A named-but-unknown region is a hard error: it means the config was not
/// validated against the live region list.
fn resolve_region<'a>(regions: &'a RegionRegistry, config: &CharacterConfig) -> &'a Region {
    let id = config.region_id.trim();
    if id.is_empty() {
        regions
            .default_region()
            .unwrap_or_else(|| panic!("no regions are loaded; regions.json must define one"))
    } else {
        regions
            .region(id)
            .unwrap_or_else(|| panic!("player config names unknown region '{id}'"))
    }
}

/// Spawns the authoritative character population at startup.
///
/// NPCs are placed at town-location spawn points; the player starts at the
/// spawn of their chosen region + starting condition (or the region default).
/// Presentation attaches visuals to these entities afterwards; it never
/// creates or owns character state itself.
#[allow(clippy::too_many_arguments)]
pub fn spawn_population(
    mut commands: Commands,
    config: Res<PopulationConfig>,
    rules: Res<GenerationRules>,
    traits: Res<CharacterTraits>,
    locations: Res<LocationRegistry>,
    regions: Res<RegionRegistry>,
    creation: Option<Res<PlayerCreation>>,
    mut population: ResMut<Population>,
    mut skip: ResMut<SkipPopulationSpawn>,
    existing: Query<Entity, With<Character>>,
) {
    // A loaded world has already spawned its population from the save.
    if skip.0 {
        skip.0 = false;
        return;
    }

    // Re-entering Playing must replace the population, never duplicate it.
    for entity in &existing {
        commands.entity(entity).despawn_recursive();
    }
    let mut rng = rand::thread_rng();
    population.ids.clear();

    let player_config = match &creation {
        Some(creation) => {
            creation
                .0
                .validate()
                .unwrap_or_else(|err| panic!("invalid player character config: {err}"));
            creation.0.clone()
        }
        None => CharacterConfig::default(),
    };
    let region = resolve_region(&regions, &player_config);
    let player_spawn = region.spawn_for(&player_config.starting_condition_id);
    let starting_career = region
        .condition(&player_config.starting_condition_id)
        .and_then(|condition| condition.career);

    let location_spawns: Vec<Position> = locations
        .all()
        .iter()
        .map(|location| Position::new(location.spawn.x, location.spawn.y, location.spawn.z))
        .collect();

    for (index, mut character) in generate_population_with(
        config.total_characters,
        Some(&player_config),
        &mut rng,
        &rules,
        &traits,
    )
    .into_iter()
    .enumerate()
    {
        population.ids.push(character.id);
        let position = if character.id == 0 {
            // The player starts where their region + starting condition say,
            // and their career reflects the chosen employment.
            if let Some(career) = starting_career {
                character.background.career = career;
            }
            Position::new(player_spawn.x, player_spawn.y, player_spawn.z)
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

/// Removes the character population when the world is left, so re-entering
/// `Playing` never leaves duplicates behind.
pub fn despawn_population(mut commands: Commands, characters: Query<Entity, With<Character>>) {
    for entity in &characters {
        commands.entity(entity).despawn_recursive();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::character::Character;
    use bevy::MinimalPlugins;

    #[test]
    fn confirming_a_player_starts_the_world_with_that_character() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::simulation::SimulationPlugin);

        // The world starts in creation: no characters yet.
        app.update();
        assert_eq!(character_count(&mut app), 0);

        // Confirm a created character.
        let mut config = CharacterConfig::balanced();
        config.name = "Test Player".to_string();
        app.world.send_event(PlayerConfirmed(config));

        // Let the confirmation be consumed, then the state transition fire.
        for _ in 0..4 {
            app.update();
        }

        assert_eq!(character_count(&mut app), 8);
        let player = app
            .world
            .query::<&Character>()
            .iter(&app.world)
            .find(|character| character.id == 0)
            .cloned()
            .expect("the player exists");
        assert_eq!(player.name, "Test Player");
        assert!(matches!(
            app.world.resource::<State<GamePhase>>().get(),
            GamePhase::Playing
        ));
    }

    fn character_count(app: &mut App) -> usize {
        app.world
            .query::<&Character>()
            .iter(&app.world)
            .count()
    }

    #[test]
    fn starting_condition_sets_the_players_career() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::simulation::SimulationPlugin);

        let mut config = CharacterConfig::balanced();
        config.region_id = "town".to_string();
        config.starting_condition_id = "trailer_park".to_string();
        app.world.send_event(PlayerConfirmed(config));
        for _ in 0..4 {
            app.update();
        }

        let player = app
            .world
            .query::<&Character>()
            .iter(&app.world)
            .find(|character| character.id == 0)
            .cloned()
            .expect("the player exists");
        assert_eq!(player.background.career, 0.5);
    }

    #[test]
    fn world_identity_is_filesystem_safe() {
        let mut config = CharacterConfig::balanced();
        config.name = "Test Player!".to_string();
        let identity = WorldIdentity::from_config(&config);
        assert_eq!(identity.name, "Test Player!");
        assert!(identity.id.starts_with("test-player-"));
        assert!(identity
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }
}
