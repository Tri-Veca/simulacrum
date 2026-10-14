//! Dev utility: boots and saves screenshots of a chosen screen.
//!
//! Usage:
//! `cargo run --example menu_screenshots -- <out.png> [width] [height] [phase]`
//! where `phase` is one of: mainmenu, worlds, createworld, mode, creator, playing.
//!
//! It writes `<out.png>` and, ~1.5 s later, `<out>-b.png`, so two frames can be
//! diffed to prove an animation is actually playing. Not part of the game.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::render::view::window::screenshot::ScreenshotManager;
use bevy::window::{PrimaryWindow, WindowPlugin, WindowResolution};

use simulacrum::app::SimulacrumPlugin;
use simulacrum::simulation::state::GamePhase;

/// Frame of the first capture.
const CAPTURE_FRAME: u32 = 150;
/// Gap between the two captures (~4 s at 60 fps).
const CAPTURE_GAP: u32 = 240;
/// Hard cap so a failed capture cannot hang the run.
const MAX_FRAME: u32 = 2400;

#[derive(Resource)]
struct ShotConfig {
    path: PathBuf,
    second: Option<PathBuf>,
    frame: u32,
    phase: Option<GamePhase>,
    phase_set: bool,
    done_at: Option<u32>,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).cloned().unwrap_or_else(|| "screen.png".into());
    let width: f32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1920.0);
    let height: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1080.0);
    let phase = args.get(4).and_then(|s| parse_phase(s));

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Simulacrum".to_string(),
                resolution: WindowResolution::new(width, height),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(SimulacrumPlugin)
        .insert_resource(ShotConfig {
            path: path.into(),
            second: None,
            frame: 0,
            phase,
            phase_set: false,
            done_at: None,
        })
        .add_systems(Update, capture)
        .run();
}

fn parse_phase(name: &str) -> Option<GamePhase> {
    match name.to_ascii_lowercase().as_str() {
        "mainmenu" => Some(GamePhase::MainMenu),
        "worlds" => Some(GamePhase::Worlds),
        "createworld" => Some(GamePhase::CreateWorld),
        "mode" => Some(GamePhase::ModeSelect),
        "creator" => Some(GamePhase::CharacterCreation),
        "playing" => Some(GamePhase::Playing),
        _ => None,
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("screen");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("png");
    path.with_file_name(format!("{stem}{suffix}.{ext}"))
}

fn written(path: &Path) -> bool {
    std::fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false)
}

fn capture(
    mut config: ResMut<ShotConfig>,
    mut manager: ResMut<ScreenshotManager>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    window: Query<Entity, With<PrimaryWindow>>,
) {
    config.frame += 1;

    if let Some(phase) = config.phase {
        if !config.phase_set && config.frame >= 4 {
            next_phase.set(phase);
            config.phase_set = true;
        }
    }

    if config.frame == CAPTURE_FRAME {
        if let Ok(entity) = window.get_single() {
            let _ = manager.save_screenshot_to_disk(entity, &config.path);
        }
    }
    if config.frame == CAPTURE_FRAME + CAPTURE_GAP {
        if let Ok(entity) = window.get_single() {
            let second = with_suffix(&config.path, "-b");
            let _ = manager.save_screenshot_to_disk(entity, &second);
            config.second = Some(second);
        }
    }

    let both_written = written(&config.path)
        && config.second.as_ref().map(|p| written(p)).unwrap_or(false);
    if both_written && config.done_at.is_none() {
        config.done_at = Some(config.frame);
    }
    if let Some(done) = config.done_at {
        if config.frame >= done + 15 {
            std::process::exit(0);
        }
    }
    if config.frame >= MAX_FRAME {
        std::process::exit(0);
    }
}
