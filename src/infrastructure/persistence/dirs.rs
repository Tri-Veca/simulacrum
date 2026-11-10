//! The on-disk game directory tree.
//!
//! Every player-facing folder lives under one root so saves, characters,
//! screenshots, memories, and config are easy to find and back up:
//!
//! ```text
//! <root>/
//!   worlds/            one folder per world
//!   PlayerCharacters/  reusable created characters
//!   screenshots/       captured frames
//!   memories/          narrative/session memories
//!   config/            settings and overrides
//! ```
//!
//! The root defaults to `./game_data` and can be overridden with the
//! `SIMULACRUM_DATA_DIR` environment variable. Directories are created at
//! startup; a failure is reported but never fatal.

use std::path::{Path, PathBuf};

use bevy::prelude::*;

/// Environment variable that overrides the data root.
pub const DATA_DIR_ENV: &str = "SIMULACRUM_DATA_DIR";

/// Default data root, relative to the working directory.
pub const DEFAULT_DATA_DIR: &str = "game_data";

/// Resolved paths for the game's on-disk tree.
#[derive(Resource, Debug, Clone)]
pub struct GameDirs {
    pub root: PathBuf,
    pub worlds: PathBuf,
    pub player_characters: PathBuf,
    pub screenshots: PathBuf,
    pub memories: PathBuf,
    pub config: PathBuf,
}

impl GameDirs {
    /// Resolves the root from the environment, then the default.
    pub fn resolve() -> Self {
        let root = std::env::var_os(DATA_DIR_ENV)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_DATA_DIR));
        Self::at(root)
    }

    /// Builds the tree paths under an explicit root (used by tests).
    pub fn at(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            worlds: root.join("worlds"),
            player_characters: root.join("PlayerCharacters"),
            screenshots: root.join("screenshots"),
            memories: root.join("memories"),
            config: root.join("config"),
            root,
        }
    }

    /// Creates every directory if it does not already exist.
    pub fn ensure(&self) -> std::io::Result<()> {
        for dir in [
            &self.worlds,
            &self.player_characters,
            &self.screenshots,
            &self.memories,
            &self.config,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    /// The folder that holds one world's data files.
    pub fn world_dir(&self, world_id: &str) -> PathBuf {
        self.worlds.join(world_id)
    }

    /// The folder for one saved player character.
    pub fn player_character_path(&self, id: &str, extension: &str) -> PathBuf {
        self.player_characters.join(format!("{id}.{extension}"))
    }

    /// Whether the root currently exists on disk.
    pub fn root_exists(&self) -> bool {
        Path::new(&self.root).is_dir()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_nest_under_the_root() {
        let dirs = GameDirs::at("some/root");
        assert_eq!(dirs.worlds, PathBuf::from("some/root/worlds"));
        assert_eq!(
            dirs.player_characters,
            PathBuf::from("some/root/PlayerCharacters")
        );
        assert_eq!(dirs.screenshots, PathBuf::from("some/root/screenshots"));
        assert_eq!(dirs.memories, PathBuf::from("some/root/memories"));
        assert_eq!(dirs.config, PathBuf::from("some/root/config"));
    }

    #[test]
    fn ensure_creates_every_directory() {
        let root = std::env::temp_dir().join(format!(
            "simulacrum_dirs_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let dirs = GameDirs::at(&root);
        dirs.ensure().expect("directories should be created");
        assert!(dirs.worlds.is_dir());
        assert!(dirs.player_characters.is_dir());
        assert!(dirs.screenshots.is_dir());
        assert!(dirs.memories.is_dir());
        assert!(dirs.config.is_dir());
        let _ = std::fs::remove_dir_all(&root);
    }
}
