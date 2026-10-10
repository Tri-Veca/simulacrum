//! Dialog-driven pathing: turns location talk into movement requests.
//!
//! This module is the deterministic bridge between conversation and the
//! simulation's movement: when a player proposes going somewhere and the
//! character agrees (or the character itself invites a trip), it emits a
//! [`PathToLocation`] for that character. The LLM only ever produced the
//! *words*; the decision to walk is made here from those words, and the walk
//! itself is owned by the simulation.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::characters::character::Character;
use crate::dialogue::dialogue::{BarkEmitted, PlayerMessage};
use crate::infrastructure::logging::log_to_session;
use crate::simulation::location::LocationRegistry;
use crate::simulation::movement::{LocationArrived, PathToLocation, Position};

/// Agreement/reply phrases that count as "yes, let's go".
const AGREEMENT_MARKERS: &[&str] = &[
    "sure", "okay", "ok", "yeah", "yes", "alright", "agreed", "let's go", "lets go", "come on",
    "fine", "sounds good", "love to", "i'd love", "absolutely", "on our way", "why not",
];

/// Invitation phrases that suggest a trip originates from a character's speech.
const INVITE_MARKERS: &[&str] = &[
    "let's go",
    "lets go",
    "let's",
    "lets",
    "wanna go",
    "want to go",
    "come with",
    "how about",
    "should we",
    "meet me at",
];

/// Locations the player proposed during an unresolved conversation turn.
///
/// Keyed by target character id. Roughly bounded: one proposal per character is
/// remembered until that character speaks, then cleared.
#[derive(Resource, Debug, Default)]
pub struct PendingLocationProposals {
    by_character: HashMap<u32, String>,
}

/// Records a location proposal whenever the player's message names a place.
pub fn capture_location_proposals(
    mut messages: EventReader<PlayerMessage>,
    registry: Res<LocationRegistry>,
    mut pending: ResMut<PendingLocationProposals>,
) {
    for message in messages.read() {
        if let Some(location) = registry.resolve(&message.text) {
            pending
                .by_character
                .insert(message.character_id, location.id.clone());
        }
    }
}

/// Turns agreed-upon location talk into simulation movement requests.
///
/// Two triggers, both deterministic:
/// 1. The player proposed a location to a character, and that character's reply
///    text agrees (e.g. "Sure, let's go").
/// 2. A character's own reply both names a location and invites a trip
///    (e.g. "Let's get some ice cream"), so they head there themselves.
pub fn resolve_location_paths(
    mut barks: EventReader<BarkEmitted>,
    registry: Res<LocationRegistry>,
    mut pending: ResMut<PendingLocationProposals>,
    mut paths: EventWriter<PathToLocation>,
) {
    for bark in barks.read() {
        let reply = bark.bubbles.join(" ").to_lowercase();

        // Trigger 1: a proposed location the character agrees to.
        if let Some(location_id) = pending.by_character.remove(&bark.speaker_id) {
            let location = registry.location(&location_id).expect("proposal was resolved");
            if contains_any(&reply, AGREEMENT_MARKERS) {
                info!(
                    "{} agrees to go to {}",
                    bark.speaker_name, location.name
                );
                log_to_session(&format!(
                    "walk {} -> {} (player proposal, agreed)",
                    bark.speaker_name, location.name
                ));
                paths.send(PathToLocation {
                    character_id: bark.speaker_id,
                    location_id: location.id.clone(),
                });
            }
            // Whether or not they agreed, the proposal is handled.
            continue;
        }

        // Trigger 2: the character themselves suggests a trip.
        if let Some(location) = registry.resolve(&reply) {
            if contains_any(&reply, INVITE_MARKERS) {
                info!(
                    "{} invites a trip to {}",
                    bark.speaker_name, location.name
                );
                log_to_session(&format!(
                    "walk {} -> {} (character invite)",
                    bark.speaker_name, location.name
                ));
                paths.send(PathToLocation {
                    character_id: bark.speaker_id,
                    location_id: location.id.clone(),
                });
            }
        }
    }
}

/// Logs where every character spawned (best-effort, for tuning sessions).
///
/// Runs at startup after the simulation has placed characters, so spawn
/// placement — and thus "was Tovi already at the gym?" questions — are
/// answerable from the session log.
pub fn log_spawn_placements(
    registry: Res<LocationRegistry>,
    characters: Query<(&Character, &Position)>,
) {
    for (character, position) in &characters {
        let label = match registry.nearest_spawn(position.x, position.z) {
            Some((location, distance)) if distance <= 4.0 => location.name.clone(),
            _ => "unlabeled area".to_string(),
        };
        let line = format!(
            "spawned id={} {} at {} ({:.1}, {:.1})",
            character.id, character.name, label, position.x, position.z
        );
        log_to_session(&line);
    }
}

/// Logs each completed walk so arrivals are visible in the session log.
pub fn log_location_arrivals(
    mut arrivals: EventReader<LocationArrived>,
    registry: Res<LocationRegistry>,
) {
    for arrival in arrivals.read() {
        let name = registry
            .location(&arrival.location_id)
            .map(|location| location.name.as_str())
            .unwrap_or("?");
        log_to_session(&format!(
            "arrived id={} at {}",
            arrival.character_id, name
        ));
    }
}

/// Whether `text` contains any of `markers` as a substring.
fn contains_any(text: &str, markers: &[&str]) -> bool {
    markers.iter().any(|marker| text.contains(marker))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulation::location::LocationRegistry;
    use crate::simulation::location::LOCATION_DATA_DIR;

    fn test_registry() -> LocationRegistry {
        LocationRegistry::load_from_dir(LOCATION_DATA_DIR).expect("load")
    }

    #[test]
    fn proposal_is_remembered_for_the_target() {
        let mut app = App::new();
        app.insert_resource(test_registry())
            .init_resource::<PendingLocationProposals>()
            .add_event::<PlayerMessage>()
            .add_systems(Update, capture_location_proposals);

        app.world.send_event(PlayerMessage {
            character_id: 4,
            text: "Hey, let's go to the ice cream shop!".to_string(),
        });
        app.update();

        let pending = app.world.resource::<PendingLocationProposals>();
        assert_eq!(pending.by_character.get(&4).unwrap(), "ice_cream_shop");
    }

    #[test]
    fn agreement_walks_the_character_to_the_proposed_place() {
        let mut app = App::new();
        app.insert_resource(test_registry())
            .init_resource::<PendingLocationProposals>()
            .add_event::<PlayerMessage>()
            .add_event::<BarkEmitted>()
            .add_event::<PathToLocation>()
            .add_systems(
                Update,
                (capture_location_proposals, resolve_location_paths).chain(),
            );

        app.world.send_event(PlayerMessage {
            character_id: 3,
            text: "Let's hit the bar?".to_string(),
        });
        app.world.send_event(BarkEmitted {
            speaker_id: 3,
            speaker_name: "Marla".to_string(),
            bubbles: vec!["Sure, let's go.".to_string()],
        });
        app.update();

        let paths = app.world.resource::<bevy::ecs::event::Events<PathToLocation>>();
        let mut reader = paths.get_reader();
        let requests: Vec<_> = reader.read(paths).collect();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].character_id, 3);
        assert_eq!(requests[0].location_id, "bar");
    }

    #[test]
    fn disagreement_does_not_start_a_walk() {
        let mut app = App::new();
        app.insert_resource(test_registry())
            .init_resource::<PendingLocationProposals>()
            .add_event::<PlayerMessage>()
            .add_event::<BarkEmitted>()
            .add_event::<PathToLocation>()
            .add_systems(
                Update,
                (capture_location_proposals, resolve_location_paths).chain(),
            );

        app.world.send_event(PlayerMessage {
            character_id: 3,
            text: "Let's hit the bar?".to_string(),
        });
        app.world.send_event(BarkEmitted {
            speaker_id: 3,
            speaker_name: "Marla".to_string(),
            bubbles: vec!["Not tonight, I'm beat.".to_string()],
        });
        app.update();

        let paths = app.world.resource::<bevy::ecs::event::Events<PathToLocation>>();
        let mut reader = paths.get_reader();
        assert_eq!(reader.read(paths).count(), 0);
    }

    #[test]
    fn character_invites() {
        let mut app = App::new();
        app.insert_resource(test_registry())
            .init_resource::<PendingLocationProposals>()
            .add_event::<BarkEmitted>()
            .add_event::<PathToLocation>()
            .add_systems(Update, resolve_location_paths);

        app.world.send_event(BarkEmitted {
            speaker_id: 7,
            speaker_name: "Rafe".to_string(),
            bubbles: vec!["Let's go grab some ice cream!".to_string()],
        });
        app.update();

        let paths = app.world.resource::<bevy::ecs::event::Events<PathToLocation>>();
        let mut reader = paths.get_reader();
        let requests: Vec<_> = reader.read(paths).collect();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].character_id, 7);
        assert_eq!(requests[0].location_id, "ice_cream_shop");
    }

    #[test]
    fn location_only_mention_does_not_walk_without_an_invite() {
        let mut app = App::new();
        app.insert_resource(test_registry())
            .init_resource::<PendingLocationProposals>()
            .add_event::<BarkEmitted>()
            .add_event::<PathToLocation>()
            .add_systems(Update, resolve_location_paths);

        // "the gym" is mentioned but nothing invites a trip.
        app.world.send_event(BarkEmitted {
            speaker_id: 5,
            speaker_name: "Bo".to_string(),
            bubbles: vec!["The gym is closed on Sundays.".to_string()],
        });
        app.update();

        let paths = app.world.resource::<bevy::ecs::event::Events<PathToLocation>>();
        let mut reader = paths.get_reader();
        assert_eq!(reader.read(paths).count(), 0);
    }
}