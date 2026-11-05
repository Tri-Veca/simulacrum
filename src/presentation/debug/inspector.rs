//! Dev tooling: bark placement and harness overrides (debug builds only).

use bevy::prelude::*;

use crate::dialogue::dialogue::{BarkRequested, DialogueDevOverrides};
use crate::infrastructure::llm::request::{BarkKind, DepthLevel, SpeakerKind};
use crate::presentation::ui::dialogue::DevDialogueSettings;
use crate::presentation::SelectedCharacter;

use super::DevMode;

/// Marker for the dev indicator text.
#[derive(Component)]
pub struct PlacementIndicatorText;

const DEPTH_ORDER: [Option<DepthLevel>; 5] = [
    None,
    Some(DepthLevel::Seed),
    Some(DepthLevel::Teaser),
    Some(DepthLevel::Thread),
    Some(DepthLevel::Arc),
];

const KIND_ORDER: [Option<SpeakerKind>; 4] = [
    None,
    Some(SpeakerKind::Nuanced),
    Some(SpeakerKind::Caricature),
    Some(SpeakerKind::Player),
];

/// Creates the (hidden) dev indicator in the top-centre, below the bean overlay.
pub fn setup_placement_indicator(mut commands: Commands) {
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
            top: Val::Px(50.0),
            left: Val::Px(400.0),
            display: Display::None,
            ..default()
        }),
        PlacementIndicatorText,
    ));
}

/// Dev hotkeys for the harness.
///
/// - `F4` cycles bark placement.
/// - `F5` cycles depth override (Auto → Seed → Teaser → Thread → Arc).
/// - `F6` cycles kind override (Auto → Nuanced → Caricature → Player).
/// - `F7` sends a `TierChanged` bark for the selected bean (if any).
pub fn dev_harness_keys(
    keys: Res<Input<KeyCode>>,
    mut dev: ResMut<DevDialogueSettings>,
    mut overrides: ResMut<DialogueDevOverrides>,
    selection: Res<SelectedCharacter>,
    mut bark_requests: EventWriter<BarkRequested>,
) {
    if keys.just_pressed(KeyCode::F4) {
        dev.placement = dev.placement.next();
    }
    if keys.just_pressed(KeyCode::F5) {
        overrides.depth = next_cycle(DEPTH_ORDER.as_slice(), overrides.depth);
    }
    if keys.just_pressed(KeyCode::F6) {
        overrides.kind = next_cycle(KIND_ORDER.as_slice(), overrides.kind);
    }
    if keys.just_pressed(KeyCode::F7) {
        if let Some(id) = selection.id {
            bark_requests.send(BarkRequested {
                character_id: id,
                kind: BarkKind::TierChanged,
            });
        }
    }
}

fn next_cycle<T: Copy + PartialEq>(order: &[Option<T>], current: Option<T>) -> Option<T> {
    let index = order
        .iter()
        .position(|value| *value == current)
        .unwrap_or(0);
    order[(index + 1) % order.len()]
}

/// Renders the current placement / override names (only in dev mode).
pub fn render_placement_indicator(
    dev: Res<DevDialogueSettings>,
    overrides: Res<DialogueDevOverrides>,
    dev_mode: Res<DevMode>,
    mut text: Query<(&mut Text, &mut Style), With<PlacementIndicatorText>>,
) {
    let display = if dev_mode.0 { Display::Flex } else { Display::None };
    let depth = match overrides.depth {
        Some(depth) => depth.label(),
        None => "Auto",
    };
    let kind = match overrides.kind {
        Some(SpeakerKind::Caricature) => "Caricature",
        Some(SpeakerKind::Nuanced) => "Nuanced",
        Some(SpeakerKind::Player) => "Player",
        None => "Auto",
    };
    let value = format!(
        "Placement: {} (F4) | Depth: {} (F5) | Kind: {} (F6) | F7=tier bark",
        dev.placement.label(),
        depth,
        kind
    );

    for (mut text, mut style) in &mut text {
        if style.display != display {
            style.display = display;
        }
        if text.sections[0].value != value {
            text.sections[0].value = value.clone();
        }
    }
}
