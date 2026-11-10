//! Save file format and IO.
//!
//! A world is one folder under `worlds/` with four sibling data files:
//!
//! ```text
//! worlds/<world_id>/
//!   header.sim   world identity + counts (read first, for listing)
//!   player.sim   the player's config, character, and position
//!   npc.sim      every NPC's character, position, and story seed
//!   region.sim   clock and social graph
//! ```
//!
//! Files are pretty-printed JSON with a `.sim` extension. Writes are atomic
//! (temp file + rename) so a crash never leaves a half-written save.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::characters::character::Character;
use crate::characters::creation::{CharacterConfig, GameMode};
use crate::narrative::storylet::Storylet;
use crate::simulation::actions::CurrentAction;
use crate::simulation::movement::Position;
use crate::simulation::relationships::Relationships;
use crate::simulation::state::WorldIdentity;
use crate::simulation::time::GameTime;

use super::dirs::GameDirs;

/// Current on-disk schema version. Bump when the shape changes.
pub const SAVE_FORMAT_VERSION: u32 = 1;

/// Data file extension for saves and character records.
pub const SAVE_EXTENSION: &str = "sim";

const HEADER_FILE: &str = "header.sim";
const PLAYER_FILE: &str = "player.sim";
const NPC_FILE: &str = "npc.sim";
const REGION_FILE: &str = "region.sim";

/// World identity + counts, small enough to read for the Worlds list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveHeader {
    pub format_version: u32,
    pub game_version: String,
    pub world_id: String,
    pub world_name: String,
    pub world_seed: u64,
    pub region_id: String,
    pub mode: GameMode,
    /// Unix seconds when the world was created.
    pub created_at: u64,
    /// Unix seconds when this save was written.
    pub saved_at: u64,
    pub character_count: u32,
}

/// The player's slice of a world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerSave {
    pub config: CharacterConfig,
    pub character: Character,
    pub position: Position,
    #[serde(default)]
    pub storylet: Option<Storylet>,
    #[serde(default)]
    pub action: CurrentAction,
}

/// One NPC's slice of a world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NpcSave {
    pub character: Character,
    pub position: Position,
    pub storylet: Option<Storylet>,
    #[serde(default)]
    pub action: CurrentAction,
}

/// One saved social-graph edge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RelationshipSave {
    pub a: u32,
    pub b: u32,
    pub affinity: f32,
    pub familiarity: f32,
}

/// The region/world slice: clock and social graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionSave {
    pub region_id: String,
    pub tick: u64,
    pub elapsed_seconds: f64,
    pub seconds_per_tick: f32,
    pub relationships: Vec<RelationshipSave>,
}

/// A complete world save, assembled from its four files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldSave {
    pub header: SaveHeader,
    pub player: PlayerSave,
    pub npcs: Vec<NpcSave>,
    pub region: RegionSave,
}

/// A reusable created character, stored under `PlayerCharacters/`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerCharacterRecord {
    pub id: String,
    pub config: CharacterConfig,
    pub created_at: u64,
}

/// Errors from saving, loading, or listing.
#[derive(Debug)]
pub enum SaveError {
    Io(std::io::Error),
    Json(serde_json::Error),
    UnsupportedVersion { found: u32, supported: u32 },
    MissingWorld(String),
    InvalidId(String),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Io(err) => write!(f, "save IO error: {err}"),
            SaveError::Json(err) => write!(f, "save data error: {err}"),
            SaveError::UnsupportedVersion { found, supported } => write!(
                f,
                "save format version {found} is newer than supported version {supported}"
            ),
            SaveError::MissingWorld(id) => write!(f, "no world save named '{id}'"),
            SaveError::InvalidId(id) => write!(
                f,
                "invalid save id '{id}': use letters, digits, '-' and '_' only"
            ),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<std::io::Error> for SaveError {
    fn from(err: std::io::Error) -> Self {
        SaveError::Io(err)
    }
}

impl From<serde_json::Error> for SaveError {
    fn from(err: serde_json::Error) -> Self {
        SaveError::Json(err)
    }
}

/// Captures the live world into a save document.
///
/// The caller supplies the character rows; the player is the row with id `0`.
/// Pure apart from reading the clock, so it is easy to test.
pub fn capture_world(
    identity: &WorldIdentity,
    creation: &CharacterConfig,
    game_time: &GameTime,
    relationships: &Relationships,
    characters: &[(&Character, &Position, Option<&Storylet>, Option<&CurrentAction>)],
) -> WorldSave {
    let mut player = None;
    let mut npcs = Vec::new();

    for (character, position, storylet, action) in characters {
        let character: &Character = *character;
        let position: &Position = *position;
        let storylet: Option<&Storylet> = *storylet;
        let action: CurrentAction = action.copied().unwrap_or_default();

        if character.id == 0 {
            player = Some(PlayerSave {
                config: creation.clone(),
                character: character.to_owned(),
                position: *position,
                storylet: storylet.cloned(),
                action,
            });
        } else {
            npcs.push(NpcSave {
                character: character.to_owned(),
                position: *position,
                storylet: storylet.cloned(),
                action,
            });
        }
    }

    let player = player.expect("capture_world requires the player character (id 0)");
    let relationships = relationships
        .entries()
        .into_iter()
        .map(|((a, b), relationship)| RelationshipSave {
            a,
            b,
            affinity: relationship.affinity,
            familiarity: relationship.familiarity,
        })
        .collect();

    let header = SaveHeader {
        format_version: SAVE_FORMAT_VERSION,
        game_version: env!("CARGO_PKG_VERSION").to_string(),
        world_id: identity.id.clone(),
        world_name: identity.name.clone(),
        world_seed: identity.seed,
        region_id: identity.region_id.clone(),
        mode: identity.mode,
        created_at: identity.created_at,
        saved_at: unix_now(),
        character_count: (npcs.len() + 1) as u32,
    };

    WorldSave {
        header,
        player,
        npcs,
        region: RegionSave {
            region_id: identity.region_id.clone(),
            tick: game_time.tick,
            elapsed_seconds: game_time.elapsed_seconds,
            seconds_per_tick: game_time.seconds_per_tick,
            relationships,
        },
    }
}

/// Writes a world save atomically.
pub fn save_world(dirs: &GameDirs, save: &WorldSave) -> Result<(), SaveError> {
    validate_id(&save.header.world_id)?;
    let dir = dirs.world_dir(&save.header.world_id);
    fs::create_dir_all(&dir)?;

    write_json(&dir.join(HEADER_FILE), &save.header)?;
    write_json(&dir.join(PLAYER_FILE), &save.player)?;
    write_json(&dir.join(NPC_FILE), &save.npcs)?;
    write_json(&dir.join(REGION_FILE), &save.region)?;
    Ok(())
}

/// Loads a world save, rejecting newer format versions.
pub fn load_world(dirs: &GameDirs, world_id: &str) -> Result<WorldSave, SaveError> {
    validate_id(world_id)?;
    let dir = dirs.world_dir(world_id);
    if !dir.is_dir() {
        return Err(SaveError::MissingWorld(world_id.to_string()));
    }

    let header: SaveHeader = read_json(&dir.join(HEADER_FILE))?;
    check_version(&header)?;
    let player: PlayerSave = read_json(&dir.join(PLAYER_FILE))?;
    let npcs: Vec<NpcSave> = read_json(&dir.join(NPC_FILE))?;
    let region: RegionSave = read_json(&dir.join(REGION_FILE))?;

    Ok(WorldSave {
        header,
        player,
        npcs,
        region,
    })
}

/// Lists saved worlds, newest save first.
///
/// Corrupt or too-new headers are skipped rather than failing the whole list.
pub fn list_worlds(dirs: &GameDirs) -> Result<Vec<SaveHeader>, SaveError> {
    let entries = match fs::read_dir(&dirs.worlds) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err.into()),
    };

    let mut headers = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let header_path = entry.path().join(HEADER_FILE);
        if !header_path.is_file() {
            continue;
        }
        if let Ok(header) = read_json::<SaveHeader>(&header_path) {
            if header.format_version <= SAVE_FORMAT_VERSION {
                headers.push(header);
            }
        }
    }

    headers.sort_by(|a, b| b.saved_at.cmp(&a.saved_at));
    Ok(headers)
}

/// Writes a reusable created character under `PlayerCharacters/`.
pub fn save_player_character(
    dirs: &GameDirs,
    record: &PlayerCharacterRecord,
) -> Result<PathBuf, SaveError> {
    validate_id(&record.id)?;
    fs::create_dir_all(&dirs.player_characters)?;
    let path = dirs.player_character_path(&record.id, SAVE_EXTENSION);
    write_json(&path, record)?;
    Ok(path)
}

/// Lists saved player characters.
pub fn list_player_characters(dirs: &GameDirs) -> Result<Vec<PlayerCharacterRecord>, SaveError> {
    let entries = match fs::read_dir(&dirs.player_characters) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err.into()),
    };

    let mut records = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some(SAVE_EXTENSION) {
            continue;
        }
        if let Ok(record) = read_json::<PlayerCharacterRecord>(&path) {
            records.push(record);
        }
    }

    records.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(records)
}

/// Loads one saved player character by id.
pub fn load_player_character(
    dirs: &GameDirs,
    id: &str,
) -> Result<PlayerCharacterRecord, SaveError> {
    validate_id(id)?;
    read_json(&dirs.player_character_path(id, SAVE_EXTENSION))
}

/// Rejects ids that could escape the data directory.
fn validate_id(id: &str) -> Result<(), SaveError> {
    let valid = !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if valid {
        Ok(())
    } else {
        Err(SaveError::InvalidId(id.to_string()))
    }
}

fn check_version(header: &SaveHeader) -> Result<(), SaveError> {
    if header.format_version > SAVE_FORMAT_VERSION {
        return Err(SaveError::UnsupportedVersion {
            found: header.format_version,
            supported: SAVE_FORMAT_VERSION,
        });
    }
    Ok(())
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, SaveError> {
    let bytes = fs::read(path)?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), SaveError> {
    let bytes = serde_json::to_vec_pretty(value)?;
    write_atomic(path, &bytes)
}

/// Writes to a sibling `.tmp` then renames over the destination.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), SaveError> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Unix seconds, or 0 if the clock is before the epoch.
pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Unix milliseconds, or 0 if the clock is before the epoch.
pub fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::generation::{generate_player, test_rules};
    use crate::characters::traits::test_traits;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn temp_dirs(label: &str) -> GameDirs {
        let root = std::env::temp_dir().join(format!(
            "simulacrum_save_{label}_{}_{}",
            std::process::id(),
            unix_now()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let dirs = GameDirs::at(&root);
        dirs.ensure().expect("dirs");
        dirs
    }

    fn player() -> Character {
        let mut rng = StdRng::seed_from_u64(1);
        generate_player(0, &mut rng, &test_rules(), &test_traits())
    }

    fn npc(id: u32) -> Character {
        let mut rng = StdRng::seed_from_u64(id as u64 + 10);
        crate::characters::generation::generate_npc(id, &mut rng, &test_rules(), &test_traits())
    }

    fn sample_world(identity: &WorldIdentity) -> WorldSave {
        let mut relationships = Relationships::default();
        relationships.adjust_affinity(0, 1, 42.0);
        relationships.adjust_familiarity(0, 1, 7.0);

        let player = player();
        let npc = npc(1);
        let player_position = Position::new(1.0, 0.0, 2.0);
        let npc_position = Position::new(3.0, 0.0, 4.0);
        let player_storylet = Storylet {
            want: "a quiet life".to_string(),
            obstacle: "a secret debt".to_string(),
            secret: "an old rival".to_string(),
            links: vec![1],
        };
        let npc_storylet = Storylet {
            want: "to be taken seriously".to_string(),
            obstacle: "a lie".to_string(),
            secret: "a hidden rival".to_string(),
            links: vec![0],
        };
        let player_action = CurrentAction::default();
        let npc_action = CurrentAction {
            action: crate::simulation::actions::Action::Work,
            remaining_ticks: 2,
        };

        let rows: Vec<(
            &Character,
            &Position,
            Option<&Storylet>,
            Option<&CurrentAction>,
        )> = vec![
            (
                &player,
                &player_position,
                Some(&player_storylet),
                Some(&player_action),
            ),
            (&npc, &npc_position, Some(&npc_storylet), Some(&npc_action)),
        ];

        let mut game_time = GameTime::default();
        game_time.tick = 12;
        game_time.elapsed_seconds = 60.0;

        capture_world(
            identity,
            &CharacterConfig::balanced(),
            &game_time,
            &relationships,
            &rows,
        )
    }

    fn identity() -> WorldIdentity {
        WorldIdentity {
            id: "test-world".to_string(),
            name: "Test World".to_string(),
            seed: 99,
            region_id: "town".to_string(),
            mode: GameMode::Normal,
            created_at: 1_700_000_000,
        }
    }

    #[test]
    fn world_save_round_trips() {
        let dirs = temp_dirs("round_trip");
        let save = sample_world(&identity());
        save_world(&dirs, &save).expect("save");

        let loaded = load_world(&dirs, "test-world").expect("load");
        assert_eq!(loaded, save);
        assert_eq!(loaded.npcs.len(), 1);
        assert_eq!(loaded.player.character.id, 0);
        assert_eq!(loaded.region.relationships.len(), 1);

        let _ = std::fs::remove_dir_all(&dirs.root);
    }

    #[test]
    fn list_worlds_reads_headers_newest_first() {
        let dirs = temp_dirs("list");
        let mut first = sample_world(&identity());
        first.header.saved_at = 10;
        save_world(&dirs, &first).expect("save first");

        let mut second = sample_world(&identity());
        second.header.world_id = "other-world".to_string();
        second.header.world_name = "Other".to_string();
        second.header.saved_at = 20;
        save_world(&dirs, &second).expect("save second");

        let headers = list_worlds(&dirs).expect("list");
        assert_eq!(headers.len(), 2);
        assert_eq!(headers[0].world_name, "Other");

        let _ = std::fs::remove_dir_all(&dirs.root);
    }

    #[test]
    fn corrupt_header_is_skipped_when_listing() {
        let dirs = temp_dirs("corrupt");
        let save = sample_world(&identity());
        save_world(&dirs, &save).expect("save");
        std::fs::write(dirs.world_dir("test-world").join(HEADER_FILE), "{ not json")
            .expect("write corrupt");

        let headers = list_worlds(&dirs).expect("list");
        assert!(headers.is_empty());

        let _ = std::fs::remove_dir_all(&dirs.root);
    }

    #[test]
    fn newer_format_is_rejected_on_load() {
        let dirs = temp_dirs("version");
        let mut save = sample_world(&identity());
        save.header.format_version = SAVE_FORMAT_VERSION + 1;
        save_world(&dirs, &save).expect("save");

        let err = load_world(&dirs, "test-world").expect_err("should reject");
        assert!(matches!(err, SaveError::UnsupportedVersion { .. }));

        let _ = std::fs::remove_dir_all(&dirs.root);
    }

    #[test]
    fn missing_world_is_a_clear_error() {
        let dirs = temp_dirs("missing");
        let err = load_world(&dirs, "nope").expect_err("should be missing");
        assert!(matches!(err, SaveError::MissingWorld(_)));
        let _ = std::fs::remove_dir_all(&dirs.root);
    }

    #[test]
    fn path_traversal_ids_are_rejected() {
        let dirs = temp_dirs("traversal");
        let save = sample_world(&identity());
        let mut bad = save.clone();
        bad.header.world_id = "../escape".to_string();
        assert!(matches!(
            save_world(&dirs, &bad),
            Err(SaveError::InvalidId(_))
        ));
        let _ = std::fs::remove_dir_all(&dirs.root);
    }

    #[test]
    fn player_character_round_trips() {
        let dirs = temp_dirs("character");
        let record = PlayerCharacterRecord {
            id: "alra-1".to_string(),
            config: CharacterConfig::balanced(),
            created_at: 5,
        };
        let path = save_player_character(&dirs, &record).expect("save");
        assert!(path.is_file());

        let loaded = load_player_character(&dirs, "alra-1").expect("load");
        assert_eq!(loaded, record);
        assert_eq!(list_player_characters(&dirs).expect("list").len(), 1);

        let _ = std::fs::remove_dir_all(&dirs.root);
    }
}
