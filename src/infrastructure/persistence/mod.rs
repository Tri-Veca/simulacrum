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
use crate::simulation::movement::Position;
use crate::simulation::relationships::Relationships;
use crate::simulation::state::{GamePhase, PlayerConfirmed, PlayerCreation, WorldIdentity};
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
            .add_systems(
                OnExit(GamePhase::Playing),
                save_world_on_exit.before(crate::simulation::state::despawn_population),
            )
            .add_systems(Update, save_created_character)
            // Covers quitting straight from the pause menu (no state exit).
            .add_systems(Last, save_on_app_exit);
    }
}

/// Captures and writes the live world when the player leaves `Playing`.
fn save_world_on_exit(
    dirs: Res<GameDirs>,
    identity: Option<Res<WorldIdentity>>,
    creation: Option<Res<PlayerCreation>>,
    game_time: Res<GameTime>,
    relationships: Res<Relationships>,
    characters: Query<(&Character, &Position, Option<&Storylet>)>,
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
    characters: Query<(&Character, &Position, Option<&Storylet>)>,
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
    characters: &Query<(&Character, &Position, Option<&Storylet>)>,
) {
    let (Some(identity), Some(creation)) = (identity, creation) else {
        return;
    };

    let rows: Vec<(&Character, &Position, Option<&Storylet>)> = characters.iter().collect();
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

        std::env::remove_var("SIMULACRUM_DATA_DIR");
        let _ = std::fs::remove_dir_all(&root);
    }
}
