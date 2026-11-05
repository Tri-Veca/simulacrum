//! Dev-mode debug overlay: bean count, tick, voice, and selected-bean info.
//!
//! Hidden unless [`DevMode`] is on. Positioned in the top-centre so it clears the
//! clock/health bar on the left and the inventory panel on the right.

use bevy::prelude::*;

use crate::characters::character::Character;
use crate::dialogue::dialogue::BarkService;
use crate::presentation::debug::DevMode;
use crate::presentation::world::spawning::Bean;
use crate::presentation::SelectedCharacter;
use crate::simulation::time::GameTime;

/// Marker for the debug overlay text.
#[derive(Component)]
pub struct DebugOverlayText;

/// Creates the (hidden) debug overlay in the top-centre.
pub fn setup_debug_overlay(mut commands: Commands) {
    commands.spawn((
        TextBundle::from_section(
            "",
            TextStyle {
                font_size: 16.0,
                color: Color::WHITE,
                ..default()
            },
        )
        .with_style(Style {
            position_type: PositionType::Absolute,
            top: Val::Px(24.0),
            left: Val::Px(400.0),
            display: Display::None,
            ..default()
        }),
        DebugOverlayText,
    ));
}

/// Updates the debug overlay with live counts and the selected bean's info.
pub fn update_debug_overlay(
    dev: Res<DevMode>,
    beans: Query<&Bean>,
    characters: Query<&Character>,
    selection: Res<SelectedCharacter>,
    game_time: Res<GameTime>,
    bark_service: Res<BarkService>,
    mut text: Query<(&mut Text, &mut Style), With<DebugOverlayText>>,
) {
    let display = if dev.0 { Display::Flex } else { Display::None };
    let count = beans.iter().count();
    let selected = selection
        .id
        .and_then(|id| characters.iter().find(|character| character.id == id))
        .map(|character| {
            format!(
                "   Sel: {} [{:?}/{:?} {}]",
                character.name,
                character.mood,
                character.goal,
                character.life_tier().label()
            )
        })
        .unwrap_or_default();
    let value = format!(
        "Beans: {count}   Tick: {}   Voice: {}{selected}",
        game_time.tick,
        bark_service.provider_name()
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
