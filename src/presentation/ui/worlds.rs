//! The Worlds screen: every world instance the player has created.
//!
//! World instances are in-memory only for now; persistence lands in v0.8 (see
//! `ROADMAP.md`). This screen is presentation-only.

use bevy::log::info;
use bevy::prelude::*;

use crate::presentation::ui::design::{self, ButtonSize, UiArt, INK_MUTED};
use crate::simulation::state::GamePhase;

/// One created world instance.
#[derive(Debug, Clone)]
pub struct WorldEntry {
    pub name: String,
    pub region: String,
    pub mode: String,
}

/// Every world instance created this session.
///
/// TODO(persistence): v0.8 moves this into `infrastructure/persistence` so
/// worlds survive restarts.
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

/// Spawns the worlds screen when its phase is entered.
pub fn setup_worlds(mut commands: Commands, art: Res<UiArt>, list: Res<WorldList>) {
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
                let label = format!("{}  ·  {}  ·  {}", world.name, world.region, world.mode);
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
    mut next_phase: ResMut<NextState<GamePhase>>,
) {
    for (interaction, action) in &mut interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match action {
            WorldsAction::Back => next_phase.set(GamePhase::MainMenu),
            // TODO: loading an existing world is not implemented yet.
            WorldsAction::Open(index) => info!("TODO: open world #{index}"),
        }
    }
}
