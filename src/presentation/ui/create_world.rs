//! Create-world flow: choose a region, then a game mode, then create a character.
//!
//! The world has five regions; only the town exists today (v0.6 adds the rest),
//! so the remaining slots show as locked. The chosen region and mode are stored
//! in [`CreationDraft`], which the character creator seeds from.

use bevy::prelude::*;

use crate::characters::creation::GameMode;
use crate::presentation::ui::creator::CreationDraft;
use crate::presentation::ui::design::{self, ButtonSize, UiArt, INK_MUTED};
use crate::simulation::region::RegionRegistry;
use crate::simulation::state::GamePhase;

/// The fixed number of regions in the finished world.
const REGION_SLOTS: usize = 5;

/// Marker for the region-selection screen.
#[derive(Component)]
pub struct CreateWorldRoot;

/// Marker for the mode-selection screen.
#[derive(Component)]
pub struct ModeRoot;

/// A region-selection button.
#[derive(Component, Clone, Copy)]
pub enum RegionAction {
    Back,
    Choose(usize),
}

/// A mode-selection button.
#[derive(Component, Clone, Copy)]
pub enum ModeAction {
    Back,
    Choose(usize),
}

/// Spawns the region-selection screen.
pub fn setup_create_world(mut commands: Commands, art: Res<UiArt>, regions: Res<RegionRegistry>) {
    let stage = design::spawn_chrome(&mut commands, &art, Some("CREATE WORLD"), CreateWorldRoot);
    commands.entity(stage).with_children(|stage| {
        subtitle(stage, "Choose a region");

        let available = regions.all().len();
        for slot in 0..REGION_SLOTS {
            let top = 250.0 + slot as f32 * 110.0;
            if slot < available {
                let region = &regions.all()[slot];
                design::button(
                    stage,
                    &art,
                    &region.name,
                    ButtonSize::Large,
                    design::absolute_center(ButtonSize::Large, top),
                    RegionAction::Choose(slot),
                );
            } else {
                spawn_locked_region(stage, top, slot + 1);
            }
        }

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
            RegionAction::Back,
        );
    });
}

/// Spawns the game-mode screen.
pub fn setup_mode_select(mut commands: Commands, art: Res<UiArt>) {
    let stage = design::spawn_chrome(&mut commands, &art, Some("GAME MODE"), ModeRoot);
    commands.entity(stage).with_children(|stage| {
        subtitle(stage, "Choose how you live and die");

        for (index, mode) in GameMode::ALL.iter().enumerate() {
            let top = 280.0 + index as f32 * 110.0;
            design::button(
                stage,
                &art,
                mode.label(),
                ButtonSize::Large,
                design::absolute_center(ButtonSize::Large, top),
                ModeAction::Choose(index),
            );
        }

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
            ModeAction::Back,
        );
    });
}

/// Despawns the region screen.
pub fn despawn_create_world(mut commands: Commands, roots: Query<Entity, With<CreateWorldRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn_recursive();
    }
}

/// Despawns the mode screen.
pub fn despawn_mode_select(mut commands: Commands, roots: Query<Entity, With<ModeRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn_recursive();
    }
}

/// Handles region-selection presses.
pub fn region_interaction(
    mut interactions: Query<(&Interaction, &RegionAction), Changed<Interaction>>,
    regions: Res<RegionRegistry>,
    mut draft: ResMut<CreationDraft>,
    mut next_phase: ResMut<NextState<GamePhase>>,
) {
    for (interaction, action) in &mut interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match action {
            RegionAction::Back => next_phase.set(GamePhase::MainMenu),
            RegionAction::Choose(index) => {
                if let Some(region) = regions.all().get(*index) {
                    draft.region_id = region.id.clone();
                    draft.starting_condition_id = region
                        .starting_conditions
                        .first()
                        .map(|condition| condition.id.clone())
                        .unwrap_or_default();
                    next_phase.set(GamePhase::ModeSelect);
                }
            }
        }
    }
}

/// Handles mode-selection presses.
pub fn mode_interaction(
    mut interactions: Query<(&Interaction, &ModeAction), Changed<Interaction>>,
    mut draft: ResMut<CreationDraft>,
    mut next_phase: ResMut<NextState<GamePhase>>,
) {
    for (interaction, action) in &mut interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match action {
            ModeAction::Back => next_phase.set(GamePhase::CreateWorld),
            ModeAction::Choose(index) => {
                if let Some(mode) = GameMode::ALL.get(*index) {
                    draft.mode = *mode;
                    next_phase.set(GamePhase::CharacterCreation);
                }
            }
        }
    }
}

fn subtitle(stage: &mut ChildBuilder, text: &str) {
    stage.spawn(
        TextBundle::from_section(
            text,
            TextStyle {
                font_size: 28.0,
                color: INK_MUTED,
                ..default()
            },
        )
        .with_style(Style {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Px(150.0),
            margin: UiRect {
                left: Val::Px(-420.0),
                ..default()
            },
            width: Val::Px(840.0),
            ..default()
        })
        .with_text_alignment(TextAlignment::Center),
    );
}

/// A locked region slot (not yet implemented).
fn spawn_locked_region(stage: &mut ChildBuilder, top: f32, number: usize) {
    let dims = ButtonSize::Large.dims();
    stage
        .spawn(NodeBundle {
            style: Style {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Px(top),
                width: Val::Px(dims.x),
                height: Val::Px(dims.y),
                margin: UiRect {
                    left: Val::Px(-dims.x / 2.0),
                    ..default()
                },
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            background_color: BackgroundColor(Color::rgb(0.87, 0.88, 0.90)),
            ..default()
        })
        .with_children(|slot| {
            slot.spawn(TextBundle::from_section(
                format!("Region {number} · coming soon"),
                TextStyle {
                    font_size: 30.0,
                    color: INK_MUTED,
                    ..default()
                },
            ));
        });
}
