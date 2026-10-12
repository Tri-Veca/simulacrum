//! On-screen narrative event log.
//!
//! Presentation only: it reads [`NarrativeEvent`]s from the narrative layer and
//! renders the most recent ones.

use bevy::prelude::*;

use crate::narrative::NarrativeEvent;

/// How many recent events to keep on screen.
const MAX_LINES: usize = 8;

/// Rolling buffer of narrative event text.
#[derive(Resource, Debug, Default)]
pub struct EventLog {
    pub lines: Vec<String>,
}

/// Marker for the event log text node.
#[derive(Component)]
pub struct EventLogText;

/// Creates the event log panel in the bottom-right corner.
pub fn setup_event_log(mut commands: Commands) {
    commands.spawn((
        TextBundle::from_section(
            "Narrative: (no events yet)",
            TextStyle {
                font_size: 14.0,
                ..default()
            },
        )
        .with_style(Style {
            position_type: PositionType::Absolute,
            bottom: Val::Px(10.0),
            right: Val::Px(10.0),
            ..default()
        }),
        EventLogText,
    ));
}

/// Records incoming narrative events, keeping only the most recent.
pub fn record_events(mut events: EventReader<NarrativeEvent>, mut log: ResMut<EventLog>) {
    for event in events.read() {
        log.lines.push(event.text.clone());
    }
    while log.lines.len() > MAX_LINES {
        log.lines.remove(0);
    }
}

/// Renders the event log text.
pub fn render_event_log(log: Res<EventLog>, mut text: Query<&mut Text, With<EventLogText>>) {
    let value = if log.lines.is_empty() {
        "Narrative: (no events yet)".to_string()
    } else {
        log.lines.join("\n")
    };
    for mut text in &mut text {
        if text.sections[0].value != value {
            text.sections[0].value = value.clone();
        }
    }
}
