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
use crate::presentation::debug::DevMode;
use crate::presentation::world::spawning::Bean;
use crate::presentation::{HoveredCharacter, SelectedCharacter};
use crate::simulation::movement::Position;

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

/// Creates the selected-character stats panel, centred and hidden by default.
pub fn setup_character_panel(mut commands: Commands) {
    let mut bundle = TextBundle::from_section(
        "",
        TextStyle {
            font_size: 16.0,
            color: Color::WHITE,
            ..default()
        },
    )
    .with_style(Style {
        position_type: PositionType::Absolute,
        left: Val::Percent(50.0),
        top: Val::Px(140.0),
        margin: UiRect {
            left: Val::Px(-260.0),
            ..default()
        },
        width: Val::Px(520.0),
        padding: UiRect::all(Val::Px(14.0)),
        display: Display::None,
        ..default()
    });
    bundle.background_color = BackgroundColor(Color::rgba(0.05, 0.06, 0.08, 0.85));
    commands.spawn((bundle, CharacterPanelText));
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

/// Tracks which bean is under the cursor (hover highlight).
pub fn update_hovered_character(
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform)>,
    beans: Query<(&Character, &GlobalTransform), With<Bean>>,
    mut hovered: ResMut<HoveredCharacter>,
) {
    let Ok(window) = windows.get_single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        if hovered.id.is_some() {
            hovered.id = None;
        }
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
    let new = best.map(|(_, id)| id);
    if hovered.id != new {
        hovered.id = new;
    }
}

/// Marker for the ground ring that highlights the hovered/selected NPC.
#[derive(Component)]
pub struct SelectionRing;

/// Creates the (hidden) ground highlight ring.
pub fn setup_selection_ring(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = meshes.add(
        shape::Torus {
            radius: 0.55,
            ring_radius: 0.055,
            subdivisions_segments: 48,
            subdivisions_sides: 8,
        }
        .into(),
    );
    let material = materials.add(StandardMaterial {
        base_color: Color::rgb(1.0, 0.82, 0.28),
        emissive: Color::rgb(1.0, 0.62, 0.12),
        ..default()
    });
    commands.spawn((
        PbrBundle {
            mesh,
            material,
            transform: Transform::from_rotation(Quat::from_rotation_x(
                std::f32::consts::FRAC_PI_2,
            )),
            visibility: Visibility::Hidden,
            ..default()
        },
        SelectionRing,
    ));
}

/// Moves the highlight ring under the hovered bean (or the selected one).
pub fn update_selection_ring(
    hovered: Res<HoveredCharacter>,
    selection: Res<SelectedCharacter>,
    beans: Query<(&Character, &Position), With<Bean>>,
    mut rings: Query<(&mut Transform, &mut Visibility), With<SelectionRing>>,
) {
    let target = hovered.id.or(selection.id);
    let Some(id) = target else {
        for (_, mut visibility) in &mut rings {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
        }
        return;
    };
    let Some((_, position)) = beans.iter().find(|(character, _)| character.id == id) else {
        return;
    };
    for (mut transform, mut visibility) in &mut rings {
        transform.translation = Vec3::new(position.x, 0.03, position.z);
        if *visibility != Visibility::Inherited {
            *visibility = Visibility::Inherited;
        }
    }
}

/// Clears world-anchored nameplates, the highlight ring, and selection when
/// leaving the world.
pub fn despawn_nameplates(
    mut commands: Commands,
    plates: Query<Entity, With<Nameplate>>,
    mut rings: Query<&mut Visibility, With<SelectionRing>>,
    mut selection: ResMut<SelectedCharacter>,
    mut hovered: ResMut<HoveredCharacter>,
) {
    for entity in &plates {
        commands.entity(entity).despawn_recursive();
    }
    for mut visibility in &mut rings {
        *visibility = Visibility::Hidden;
    }
    selection.id = None;
    hovered.id = None;
}

/// Positions nameplates over their beans, highlights hover/selection, and shows
/// the interest tier only in dev mode.
pub fn update_nameplates(
    cameras: Query<(&Camera, &GlobalTransform)>,
    beans: Query<(&Character, &GlobalTransform), With<Bean>>,
    interests: Res<InterestMap>,
    selection: Res<SelectedCharacter>,
    hovered: Res<HoveredCharacter>,
    dev: Res<DevMode>,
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

                let selected = selection.id == Some(plate.character_id);
                let is_hovered = hovered.id == Some(plate.character_id);
                // Interest tier is developer information: only show it in dev mode.
                let tier = if dev.0 {
                    format!(" - {}", interests.tier(plate.character_id).label())
                } else {
                    String::new()
                };
                let value = if selected {
                    format!("> {name}{tier} <")
                } else {
                    format!("{name}{tier}")
                };
                if text.sections[0].value != value {
                    text.sections[0].value = value;
                }
                let color = if selected {
                    Color::rgb(1.0, 0.84, 0.32)
                } else if is_hovered {
                    Color::rgb(0.55, 0.95, 1.0)
                } else {
                    Color::rgba(1.0, 1.0, 1.0, 0.88)
                };
                if text.sections[0].style.color != color {
                    text.sections[0].style.color = color;
                }
            }
            None => {
                style.display = Display::None;
            }
        }
    }
}

/// Renders the detailed narrative panel for the selected character (dev mode).
pub fn render_character_panel(
    selection: Res<SelectedCharacter>,
    dev: Res<DevMode>,
    characters: Query<(&Character, Option<&Storylet>)>,
    interests: Res<InterestMap>,
    mut text: Query<(&mut Text, &mut Style), With<CharacterPanelText>>,
) {
    let value = if !dev.0 {
        String::new()
    } else {
        match selection.id {
            None => String::new(),
            Some(id) => characters
                .iter()
                .find(|(character, _)| character.id == id)
                .map(|(character, storylet)| describe(character, storylet, interests.get(id)))
                .unwrap_or_else(|| "Character not found.".to_string()),
        }
    };
    let display = if dev.0 && selection.id.is_some() {
        Display::Flex
    } else {
        Display::None
    };

    for (mut text, mut style) in &mut text {
        if style.display != display {
            style.display = display;
        }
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
