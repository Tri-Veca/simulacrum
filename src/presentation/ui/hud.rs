//! Basic debug HUD.

use bevy::prelude::*;

use crate::dialogue::dialogue::BarkService;
use crate::presentation::world::spawning::Bean;
use crate::simulation::time::GameTime;

/// Marker for the debug overlay text.
#[derive(Component)]
pub struct DebugOverlayText;

/// Creates the debug overlay in the top-left corner.
pub fn setup_debug_overlay(mut commands: Commands) {
    commands.spawn((
        TextBundle::from_section(
            "",
            TextStyle {
                font_size: 20.0,
                ..default()
            },
        )
        .with_style(Style {
            position_type: PositionType::Absolute,
            top: Val::Px(10.0),
            left: Val::Px(10.0),
            ..default()
        }),
        DebugOverlayText,
    ));
}

/// Updates the debug overlay with live counts from the simulation.
pub fn update_debug_overlay(
    beans: Query<&Bean>,
    game_time: Res<GameTime>,
    bark_service: Res<BarkService>,
    mut text: Query<&mut Text, With<DebugOverlayText>>,
) {
    let count = beans.iter().count();
    for mut text in &mut text {
        text.sections[0].value = format!(
            "Beans: {count}   Tick: {}   Voice: {}",
            game_time.tick,
            bark_service.provider_name()
        );
    }
}
