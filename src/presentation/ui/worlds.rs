//! The Worlds screen: every world instance the player has created.
//!
//! Worlds are saved on disk under `GameDirs::worlds`; this screen lists their
//! headers and is presentation-only.

use bevy::prelude::*;

use crate::infrastructure::persistence::{GameDirs, LoadWorldRequested};
use crate::presentation::ui::design::{self, ButtonSize, UiArt, INK_MUTED};
use crate::simulation::region::RegionRegistry;
use crate::simulation::state::GamePhase;

/// One created world instance.
#[derive(Debug, Clone)]
pub struct WorldEntry {
    pub id: String,
    pub name: String,
    pub region: String,
    pub mode: String,
}

/// The worlds shown on the Worlds screen.
///
/// Refreshed from the save headers on entering the phase, so saved worlds
/// survive restarts.
#[derive(Resource, Debug, Default)]
pub struct WorldList {
    pub worlds: Vec<WorldEntry>,
}

/// Marker for the worlds screen hierarchy.
#[derive(Component)]
pub struct WorldsRoot;

/// A worlds-screen button.
#[derive(Component, Clone, Copy)]
pub enum WorldsAction {
    Back,
    Open(usize),
}

/// Refreshes the worlds list from the saves on disk.
///
/// Runs on entering the Worlds phase so saved worlds survive restarts. A read
/// failure leaves the previous list intact.
pub fn refresh_world_list(dirs: Res<GameDirs>, mut list: ResMut<WorldList>) {
    match crate::infrastructure::persistence::list_worlds(&dirs) {
        Ok(headers) => {
            list.worlds = headers
                .into_iter()
                .map(|header| WorldEntry {
                    id: header.world_id,
                    name: header.world_name,
                    region: header.region_id,
                    mode: header.mode.label().to_string(),
                })
                .collect();
        }
        Err(err) => bevy::log::warn!("failed to list worlds: {err}"),
    }
}

/// Spawns the worlds screen when its phase is entered.
pub fn setup_worlds(
    mut commands: Commands,
    art: Res<UiArt>,
    list: Res<WorldList>,
    regions: Res<RegionRegistry>,
) {
    let stage = design::spawn_chrome(&mut commands, &art, Some("WORLDS"), WorldsRoot);
    commands.entity(stage).with_children(|stage| {
        stage.spawn(TextBundle::from_section(
            format!("{} world instance(s)", list.worlds.len()),
            TextStyle {
                font_size: 28.0,
                color: INK_MUTED,
                ..default()
            },
        ).with_style(Style {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Px(140.0),
            margin: UiRect {
                left: Val::Px(-300.0),
                ..default()
            },
            width: Val::Px(600.0),
            ..default()
        }).with_text_alignment(TextAlignment::Center));

        if list.worlds.is_empty() {
            stage.spawn(TextBundle::from_section(
                "No worlds yet.\nCreate one from the home screen.",
                TextStyle {
                    font_size: 34.0,
                    color: INK_MUTED,
                    ..default()
                },
            ).with_style(Style {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Px(360.0),
                margin: UiRect {
                    left: Val::Px(-420.0),
                    ..default()
                },
                width: Val::Px(840.0),
                ..default()
            }).with_text_alignment(TextAlignment::Center));
        } else {
            for (index, world) in list.worlds.iter().take(5).enumerate() {
                let top = 260.0 + index as f32 * 110.0;
                let region = regions
                    .region(&world.region)
                    .map(|region| region.name.clone())
                    .unwrap_or_else(|| world.region.clone());
                let label = format!("{}  -  {}  -  {}", world.name, region, world.mode);
                design::button(
                    stage,
                    &art,
                    &label,
                    ButtonSize::Large,
                    design::absolute_center(ButtonSize::Large, top),
                    WorldsAction::Open(index),
                );
            }
        }

        // Back (small, top-left).
        design::button(
            stage,
            &art,
            "Back",
            ButtonSize::Small,
            Style {
                position_type: PositionType::Absolute,
                left: Val::Px(60.0),
                top: Val::Px(40.0),
                ..default()
            },
            WorldsAction::Back,
        );
    });
}

/// Despawns the worlds screen when its phase is exited.
pub fn despawn_worlds(mut commands: Commands, roots: Query<Entity, With<WorldsRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn_recursive();
    }
}

/// Handles worlds-screen button presses.
pub fn worlds_interaction(
    mut interactions: Query<(&Interaction, &WorldsAction), Changed<Interaction>>,
    list: Res<WorldList>,
    mut load_requests: EventWriter<LoadWorldRequested>,
    mut next_phase: ResMut<NextState<GamePhase>>,
) {
    for (interaction, action) in &mut interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match action {
            WorldsAction::Back => next_phase.set(GamePhase::MainMenu),
            WorldsAction::Open(index) => {
                if let Some(world) = list.worlds.get(*index) {
                    load_requests.send(LoadWorldRequested {
                        world_id: world.id.clone(),
                    });
                }
            }
        }
    }
}
