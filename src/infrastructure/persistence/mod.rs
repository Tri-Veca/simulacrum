//! Save/load persistence: the on-disk game tree, world saves, and character
//! records.
//!
//! The simulation owns the data; this module only reads it and writes files.
//! The game tree is resolved once at startup and inserted as [`GameDirs`].

pub mod dirs;
pub mod save;

pub use dirs::GameDirs;
pub use save::{
    capture_world, list_player_characters, list_worlds, load_player_character, load_world,
    save_player_character, save_world, PlayerCharacterRecord, SaveError, SaveHeader, WorldSave,
    SAVE_EXTENSION, SAVE_FORMAT_VERSION,
};

use bevy::app::AppExit;
use bevy::prelude::*;

use crate::characters::character::Character;
use crate::characters::creation::CharacterConfig;
use crate::narrative::storylet::Storylet;
use crate::simulation::actions::CurrentAction;
use crate::simulation::movement::Position;
use crate::simulation::relationships::{Relationship, Relationships};
use crate::simulation::state::{
    GamePhase, PlayerConfirmed, PlayerCreation, Population, SkipPopulationSpawn, WorldIdentity,
};
use crate::simulation::time::GameTime;

/// Creates the game directory tree, saves on leaving a world, and stores each
/// newly created player character.
pub struct PersistencePlugin;

impl Plugin for PersistencePlugin {
    fn build(&self, app: &mut App) {
        let dirs = GameDirs::resolve();
        if let Err(err) = dirs.ensure() {
            bevy::log::warn!("failed to create game data directories: {err}");
        }

        app.insert_resource(dirs)
            .add_event::<LoadWorldRequested>()
            .add_systems(
                OnExit(GamePhase::Playing),
                save_world_on_exit.before(crate::simulation::state::despawn_population),
            )
            .add_systems(Update, (save_created_character, handle_load_requests))
            // Covers quitting straight from the pause menu (no state exit).
            .add_systems(Last, save_on_app_exit);
    }
}

/// Requests loading a saved world from the Worlds screen.
#[derive(Event, Debug, Clone)]
pub struct LoadWorldRequested {
    pub world_id: String,
}

/// Loads a saved world, restores its state, and enters `Playing`.
///
/// The population is spawned here; `SkipPopulationSpawn` stops the normal
/// `OnEnter(Playing)` spawner from generating a second set.
fn handle_load_requests(
    mut requests: EventReader<LoadWorldRequested>,
    dirs: Res<GameDirs>,
    mut commands: Commands,
    mut next: ResMut<NextState<GamePhase>>,
    mut skip: ResMut<SkipPopulationSpawn>,
    existing: Query<Entity, With<Character>>,
) {
    for request in requests.read() {
        let save = match load_world(&dirs, &request.world_id) {
            Ok(save) => save,
            Err(err) => {
                bevy::log::warn!("failed to load world '{}': {err}", request.world_id);
                continue;
            }
        };

        // Replace any live population.
        for entity in &existing {
            commands.entity(entity).despawn_recursive();
        }

        commands.insert_resource(PlayerCreation(save.player.config.clone()));
        commands.insert_resource(WorldIdentity {
            id: save.header.world_id.clone(),
            name: save.header.world_name.clone(),
            seed: save.header.world_seed,
            region_id: save.header.region_id.clone(),
            mode: save.header.mode,
            created_at: save.header.created_at,
        });

        let mut game_time = GameTime::default();
        game_time.restore(
            save.region.tick,
            save.region.elapsed_seconds,
            save.region.seconds_per_tick,
        );
        commands.insert_resource(game_time);

        let relationships = Relationships::from_entries(
            save.region
                .relationships
                .iter()
                .map(|entry| {
                    (
                        (entry.a, entry.b),
                        Relationship {
                            affinity: entry.affinity,
                            familiarity: entry.familiarity,
                        },
                    )
                }),
        );
        commands.insert_resource(relationships);

        let mut ids = Vec::with_capacity(save.npcs.len() + 1);
        ids.push(save.player.character.id);

        {
            let mut player = commands.spawn((
                save.player.character.clone(),
                save.player.position,
                save.player.action,
            ));
            if let Some(storylet) = &save.player.storylet {
                player.insert(storylet.clone());
            }
        }

        for npc in &save.npcs {
            ids.push(npc.character.id);
            let mut entity = commands.spawn((
                npc.character.clone(),
                npc.position,
                npc.action,
            ));
            if let Some(storylet) = &npc.storylet {
                entity.insert(storylet.clone());
            }
        }

        commands.insert_resource(Population { ids });
        skip.0 = true;
        next.set(GamePhase::Playing);
        info!(
            "loading world '{}' ({} characters)",
            save.header.world_name, save.header.character_count
        );
    }
}

/// Captures and writes the live world when the player leaves `Playing`.
fn save_world_on_exit(
    dirs: Res<GameDirs>,
    identity: Option<Res<WorldIdentity>>,
    creation: Option<Res<PlayerCreation>>,
    game_time: Res<GameTime>,
    relationships: Res<Relationships>,
    characters: Query<(&Character, &Position, Option<&Storylet>, Option<&CurrentAction>)>,
) {
    write_live_world(
        &dirs,
        identity.as_deref(),
        creation.as_deref(),
        &game_time,
        &relationships,
        &characters,
    );
}

/// Captures and writes the live world when the app is exiting.
fn save_on_app_exit(
    mut exits: EventReader<AppExit>,
    dirs: Res<GameDirs>,
    identity: Option<Res<WorldIdentity>>,
    creation: Option<Res<PlayerCreation>>,
    game_time: Res<GameTime>,
    relationships: Res<Relationships>,
    characters: Query<(&Character, &Position, Option<&Storylet>, Option<&CurrentAction>)>,
) {
    if exits.read().next().is_none() {
        return;
    }
    write_live_world(
        &dirs,
        identity.as_deref(),
        creation.as_deref(),
        &game_time,
        &relationships,
        &characters,
    );
}

fn write_live_world(
    dirs: &GameDirs,
    identity: Option<&WorldIdentity>,
    creation: Option<&PlayerCreation>,
    game_time: &GameTime,
    relationships: &Relationships,
    characters: &Query<(&Character, &Position, Option<&Storylet>, Option<&CurrentAction>)>,
) {
    let (Some(identity), Some(creation)) = (identity, creation) else {
        return;
    };

    let rows: Vec<(
        &Character,
        &Position,
        Option<&Storylet>,
        Option<&CurrentAction>,
    )> = characters.iter().collect();
    let world = capture_world(identity, &creation.0, game_time, relationships, &rows);

    match save_world(dirs, &world) {
        Ok(()) => info!(
            "saved world '{}' to {} ({} characters)",
            identity.name,
            dirs.world_dir(&identity.id).display(),
            world.header.character_count
        ),
        Err(err) => bevy::log::warn!("failed to save world '{}': {err}", identity.name),
    }
}

/// Stores each newly created player character under `PlayerCharacters/`.
fn save_created_character(dirs: Res<GameDirs>, mut confirmations: EventReader<PlayerConfirmed>) {
    for PlayerConfirmed(config) in confirmations.read() {
        let record = player_character_record(config);
        if let Err(err) = save_player_character(&dirs, &record) {
            bevy::log::warn!("failed to save player character '{}': {err}", record.id);
        }
    }
}

/// Builds a reusable character record from a confirmed config.
pub fn player_character_record(config: &CharacterConfig) -> PlayerCharacterRecord {
    let name = if config.name.trim().is_empty() {
        "player".to_string()
    } else {
        config.name.trim().to_string()
    };
    let created_at = save::unix_now();
    PlayerCharacterRecord {
        id: format!("{}-{}", slugify(&name), save::unix_millis()),
        config: config.clone(),
        created_at,
    }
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
        "player".to_string()
    } else {
        slug
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_character_record_has_a_filesystem_safe_id() {
        let mut config = CharacterConfig::balanced();
        config.name = "Alra Vex!".to_string();
        let record = player_character_record(&config);
        assert!(record.id.starts_with("alra-vex-"));
        assert!(record
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn unnamed_player_character_still_gets_an_id() {
        let config = CharacterConfig::balanced();
        let record = player_character_record(&config);
        assert!(record.id.starts_with("player-"));
    }

    #[test]
    fn confirming_a_player_writes_world_and_character_files() {
        let root = std::env::temp_dir().join(format!(
            "simulacrum_persist_e2e_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::env::set_var("SIMULACRUM_DATA_DIR", &root);

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::simulation::SimulationPlugin);
        app.add_plugins(crate::narrative::NarrativePlugin);
        app.add_plugins(PersistencePlugin);

        let mut config = CharacterConfig::balanced();
        config.name = "E2E Player".to_string();
        app.world.send_event(PlayerConfirmed(config));

        // Confirm, spawn, and attach story seeds.
        for _ in 0..8 {
            app.update();
        }
        let storylets = app
            .world
            .query::<&Storylet>()
            .iter(&app.world)
            .count();
        assert_eq!(storylets, 8, "every spawned character should get a seed");

        // Leaving Playing auto-saves the world.
        app.world
            .resource_mut::<NextState<GamePhase>>()
            .set(GamePhase::MainMenu);
        for _ in 0..4 {
            app.update();
        }

        let dirs = GameDirs::at(&root);
        let headers = list_worlds(&dirs).expect("list worlds");
        assert_eq!(headers.len(), 1);
        assert_eq!(headers[0].world_name, "E2E Player");
        assert_eq!(headers[0].character_count, 8);

        let world = load_world(&dirs, &headers[0].world_id).expect("load world");
        assert_eq!(world.npcs.len(), 7);
        assert!(world.npcs.iter().all(|npc| npc.storylet.is_some()));

        let characters = list_player_characters(&dirs).expect("list characters");
        assert_eq!(characters.len(), 1);
        assert_eq!(characters[0].config.name, "E2E Player");

        // Re-open the saved world: it should restore, not regenerate.
        let saved_player_position = world.player.position;
        let saved_npc_count = world.npcs.len();
        app.world.send_event(LoadWorldRequested {
            world_id: headers[0].world_id.clone(),
        });
        for _ in 0..8 {
            app.update();
        }

        assert!(matches!(
            app.world.resource::<State<GamePhase>>().get(),
            GamePhase::Playing
        ));
        let restored: Vec<(u32, Position)> = app
            .world
            .query::<(&Character, &Position)>()
            .iter(&app.world)
            .map(|(character, position)| (character.id, *position))
            .collect();
        assert_eq!(restored.len(), saved_npc_count + 1);
        let restored_player = restored
            .iter()
            .find(|(id, _)| *id == 0)
            .map(|(_, position)| *position)
            .expect("restored player");
        assert_eq!(restored_player, saved_player_position);

        std::env::remove_var("SIMULACRUM_DATA_DIR");
        let _ = std::fs::remove_dir_all(&root);
    }
}
