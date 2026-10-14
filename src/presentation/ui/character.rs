//! Character presentation: world-anchored nameplates and a selected-character
//! narrative panel.
//!
//! Presentation only: it reads simulation and narrative state and renders it.
//! Bean selection is presentation-owned UI state.

use bevy::prelude::*;
use bevy::ui::UiScale;
use std::collections::{HashMap, HashSet};

use crate::characters::character::Character;
use crate::narrative::interest::{Interest, InterestMap};
use crate::narrative::storylet::Storylet;
use crate::presentation::world::spawning::Bean;
use crate::presentation::SelectedCharacter;

/// How close (in logical pixels) a click must land to a bean to select it.
const CLICK_RADIUS: f32 = 48.0;

/// World-space height of a bean capsule (mirrors `spawning::BEAN_HEIGHT`).
const BEAN_HEIGHT: f32 = 1.6;
/// How far above a bean's center its nameplate is anchored, in world units.
const NAMEPLATE_ANCHOR_Y: f32 = BEAN_HEIGHT / 2.0 + 0.15;

/// A screen-space label anchored above a bean.
#[derive(Component)]
pub struct Nameplate {
    pub character_id: u32,
}

/// Marker for the selected-character narrative panel.
#[derive(Component)]
pub struct CharacterPanelText;

/// Creates the selected-character panel on the left side.
pub fn setup_character_panel(mut commands: Commands) {
    commands.spawn((
        TextBundle::from_section(
            "",
            TextStyle {
                font_size: 14.0,
                color: Color::WHITE,
                ..default()
            },
        )
        .with_style(Style {
            position_type: PositionType::Absolute,
            top: Val::Px(58.0),
            left: Val::Px(10.0),
            max_width: Val::Px(360.0),
            ..default()
        }),
        CharacterPanelText,
    ));
}

/// Spawns one nameplate per character that does not have one yet.
///
/// Runs every frame rather than once, because the population now appears when
/// the player finishes creating a character rather than at startup.
pub fn spawn_nameplates(
    mut commands: Commands,
    characters: Query<&Character>,
    plates: Query<&Nameplate>,
) {
    let existing: HashSet<u32> = plates.iter().map(|plate| plate.character_id).collect();
    for character in &characters {
        if existing.contains(&character.id) {
            continue;
        }
        commands.spawn((
            TextBundle::from_section(
                character.name.clone(),
                TextStyle {
                    font_size: 13.0,
                    color: Color::WHITE,
                    ..default()
                },
            )
            .with_style(Style {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                ..default()
            }),
            Nameplate {
                character_id: character.id,
            },
        ));
    }
}

/// Selects the nearest bean under the cursor when the left mouse button is used.
pub fn select_character_on_click(
    mouse_buttons: Res<Input<MouseButton>>,
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform)>,
    beans: Query<(&Character, &GlobalTransform), With<Bean>>,
    ui_interactions: Query<&Interaction>,
    mut selection: ResMut<SelectedCharacter>,
) {
    if !mouse_buttons.just_pressed(MouseButton::Left) {
        return;
    }

    // Ignore clicks that land on UI (buttons) so pressing Talk doesn't
    // deselect the bean we are about to talk to.
    if ui_interactions
        .iter()
        .any(|interaction| *interaction != Interaction::None)
    {
        return;
    }

    let Ok(window) = windows.get_single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let Ok((camera, camera_transform)) = cameras.get_single() else {
        return;
    };

    let mut best: Option<(f32, u32)> = None;
    for (character, transform) in &beans {
        if let Some(screen) = camera.world_to_viewport(camera_transform, transform.translation()) {
            let distance = screen.distance(cursor);
            if distance <= CLICK_RADIUS && best.map_or(true, |(d, _)| distance < d) {
                best = Some((distance, character.id));
            }
        }
    }

    if let Some((_, id)) = best {
        selection.id = Some(id);
    } else {
        // Clicking empty space clears the selection.
        selection.id = None;
    }
}

/// Positions nameplates over their beans and tints them by interest tier.
pub fn update_nameplates(
    cameras: Query<(&Camera, &GlobalTransform)>,
    beans: Query<(&Character, &GlobalTransform), With<Bean>>,
    interests: Res<InterestMap>,
    selection: Res<SelectedCharacter>,
    ui_scale: Res<UiScale>,
    mut plates: Query<(&Nameplate, &Node, &mut Style, &mut Text)>,
) {
    let Ok((camera, camera_transform)) = cameras.get_single() else {
        return;
    };

    // `world_to_viewport` returns logical window pixels; UI `Val::Px` is in UI
    // units, which are `UiScale`-scaled. Dividing keeps the labels locked to the
    // beans at every resolution.
    let scale = (ui_scale.0 as f32).max(1e-6);

    let mut positions: HashMap<u32, (Vec2, &str)> = HashMap::new();
    for (character, transform) in &beans {
        // Anchor at the top of the bean (its head), not its centre.
        let head = transform.translation() + Vec3::new(0.0, NAMEPLATE_ANCHOR_Y, 0.0);
        if let Some(screen) = camera.world_to_viewport(camera_transform, head) {
            positions.insert(character.id, (screen, character.name.as_str()));
        }
    }

    for (plate, node, mut style, mut text) in &mut plates {
        match positions.get(&plate.character_id) {
            Some((screen, name)) => {
                style.display = Display::Flex;
                // Centre the label horizontally above the head.
                style.left = Val::Px(screen.x / scale - node.size().x * 0.5);
                style.top = Val::Px(screen.y / scale - 6.0);

                let tier = interests.tier(plate.character_id);
                let selected = selection.id == Some(plate.character_id);

                let value = if selected {
                    format!("> {name} · {} <", tier.label())
                } else {
                    format!("{name} · {}", tier.label())
                };
                if text.sections[0].value != value {
                    text.sections[0].value = value;
                }
            }
            None => {
                style.display = Display::None;
            }
        }
    }
}

/// Renders the detailed narrative panel for the selected character.
pub fn render_character_panel(
    selection: Res<SelectedCharacter>,
    characters: Query<(&Character, Option<&Storylet>)>,
    interests: Res<InterestMap>,
    mut text: Query<&mut Text, With<CharacterPanelText>>,
) {
    let value = match selection.id {
        None => String::new(),
        Some(id) => characters
            .iter()
            .find(|(character, _)| character.id == id)
            .map(|(character, storylet)| describe(character, storylet, interests.get(id)))
            .unwrap_or_else(|| "Character not found.".to_string()),
    };

    for mut text in &mut text {
        if text.sections[0].value != value {
            text.sections[0].value = value.clone();
        }
    }
}

fn describe(character: &Character, storylet: Option<&Storylet>, interest: Interest) -> String {
    let stats = character.stats;
    let background = character.background;
    let mut output = String::new();

    output.push_str(&format!(
        "{}   [{}]\n",
        character.name,
        character.life_tier().label()
    ));
    output.push_str(&format!(
        "{:?}   Goal: {:?}   MBTI: {}\n",
        character.mood,
        character.goal,
        character.personality.code()
    ));
    output.push_str(&format!(
        "INT {}  MAT {}  AGY {}  LIK {}  COO {}  QUI {}\n",
        stats.intelligence,
        stats.maturity,
        stats.agency,
        stats.likability,
        stats.cool,
        stats.quirky
    ));
    output.push_str(&format!(
        "Joy {:.1}  Career {:.1}  Stress {:.1}  Rel {:.1}  Health {:.0}\n",
        background.joy,
        background.career,
        background.stress,
        background.relationships,
        character.health.0
    ));
    output.push_str(&format!(
        "Interest: {:.1}  ({})\n",
        interest.score,
        interest.tier.label()
    ));

    match storylet {
        Some(storylet) => {
            output.push_str(&format!("\nWants: {}\n", storylet.want));
            output.push_str(&format!("Obstacle: {}\n", storylet.obstacle));
            output.push_str(&format!("Secret: {}\n", storylet.secret));
            if storylet.links.is_empty() {
                output.push_str("Links: none");
            } else {
                let links: Vec<String> = storylet.links.iter().map(|id| format!("#{id}")).collect();
                output.push_str(&format!("Links: {}", links.join(", ")));
            }
        }
        None => output.push_str("\n(no story seed yet)"),
    }

    output
}
