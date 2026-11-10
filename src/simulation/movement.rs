//! Authoritative character movement: positions and walking to town locations.
//!
//! This is the only place character world positions change. Movement is
//! requested through [`PathToLocation`] events (raised by the dialogue layer
//! when a location is agreed on); the simulation resolves them against the
//! location registry and advances positions toward the target.
//!
//! Walking advances with real frame time (like the sim clock itself does in
//! `time::advance_game_time`), so the motion reads as continuous movement while
//! the position stays authoritative state owned by this module alone.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::characters::character::{Character, CharacterKind};
use crate::simulation::location::LocationRegistry;
use crate::simulation::time::GameTime;

/// Walk speed in world units per second.
pub const WALK_SPEED_UNITS_PER_SEC: f32 = 6.0;

/// Player-controlled move speed in world units per second.
pub const PLAYER_SPEED_UNITS_PER_SEC: f32 = 7.0;

/// Player sprint speed in world units per second.
pub const PLAYER_RUN_SPEED_UNITS_PER_SEC: f32 = 12.0;

/// Distance at which a walk is considered complete.
pub const ARRIVE_EPSILON: f32 = 0.35;

/// A character's authoritative world position (y is height above ground).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Position {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Horizontal distance to another position (ignores height).
    pub fn distance_xz(&self, other: &Position) -> f32 {
        let dx = self.x - other.x;
        let dz = self.z - other.z;
        (dx * dx + dz * dz).sqrt()
    }

    /// Moves up to `max_step` units toward `target` on the ground plane.
    /// Returns the distance actually moved.
    fn step_toward(&mut self, target: &Position, max_step: f32) -> f32 {
        let dx = target.x - self.x;
        let dz = target.z - self.z;
        let distance = (dx * dx + dz * dz).sqrt();
        if distance <= f32::EPSILON {
            return 0.0;
        }
        let step = max_step.min(distance);
        self.x += dx / distance * step;
        self.z += dz / distance * step;
        self.y = target.y;
        step
    }
}

/// The location a character is walking toward, if any.
#[derive(Component, Debug, Clone)]
pub struct WalkTarget {
    pub location_id: String,
}

/// Requests the simulation walk `character_id` to the town location.
///
/// This event is the only way to start a walk: it is sent by dialogue (or
/// tests) and consumed exclusively by the movement system, preserving the
/// simulation as the single source of truth.
#[derive(Event, Debug, Clone)]
pub struct PathToLocation {
    pub character_id: u32,
    pub location_id: String,
}

/// Emitted once a character arrives at its walk target.
#[derive(Event, Debug, Clone)]
pub struct LocationArrived {
    pub character_id: u32,
    pub location_id: String,
}

/// A frame of player movement input, in world-space XZ.
///
/// Sent by the presentation controller; the simulation is the only thing that
/// turns it into a new [`Position`]. `dx`/`dz` are a direction (not a delta) and
/// need not be normalized. Sending an intent cancels any in-progress location
/// walk so manual control always wins.
#[derive(Event, Debug, Clone, Copy)]
pub struct PlayerMoveIntent {
    pub dx: f32,
    pub dz: f32,
    /// Whether the player is sprinting.
    pub run: bool,
    /// Speed multiplier in `0.0..=1.0`, used to ease the player to a stop.
    pub scale: f32,
}

/// Applies the latest player movement intent to the player's authoritative
/// position, at [`PLAYER_SPEED_UNITS_PER_SEC`].
///
/// Follows the sim clock: when the game is paused, the player does not move.
pub fn apply_player_move_intent(
    mut commands: Commands,
    mut intents: EventReader<PlayerMoveIntent>,
    game_time: Res<GameTime>,
    real_time: Res<Time>,
    mut players: Query<(Entity, &Character, &mut Position, Option<&WalkTarget>)>,
) {
    // Keep only the most recent intent for this frame.
    let mut direction = Vec2::ZERO;
    let mut run = false;
    let mut scale = 1.0;
    let mut requested = false;
    for intent in intents.read() {
        direction = Vec2::new(intent.dx, intent.dz);
        run = intent.run;
        scale = intent.scale.clamp(0.0, 1.0);
        requested = true;
    }
    if !requested || game_time.paused {
        return;
    }
    let length_sq = direction.length_squared();
    if length_sq <= f32::EPSILON {
        return;
    }
    let direction = direction / length_sq.sqrt();
    let speed = if run {
        PLAYER_RUN_SPEED_UNITS_PER_SEC
    } else {
        PLAYER_SPEED_UNITS_PER_SEC
    };
    let step = speed * scale * real_time.delta_seconds();

    for (entity, character, mut position, walk_target) in &mut players {
        if character.kind != CharacterKind::Player {
            continue;
        }
        position.x += direction.x * step;
        position.z += direction.y * step;
        if walk_target.is_some() {
            commands.entity(entity).remove::<WalkTarget>();
        }
    }
}

/// Resolves pending walk requests into `WalkTarget` components.
pub fn apply_path_requests(
    mut commands: Commands,
    mut requests: EventReader<PathToLocation>,
    registry: Res<LocationRegistry>,
    characters: Query<(Entity, &Character)>,
) {
    for request in requests.read() {
        let Some(location) = registry.location(&request.location_id) else {
            continue;
        };
        let Some((entity, _)) = characters
            .iter()
            .find(|(_, character)| character.id == request.character_id)
        else {
            continue;
        };
        commands.entity(entity).insert(WalkTarget {
            location_id: location.id.clone(),
        });
    }
}

/// Advances walking characters toward their targets.
///
/// Walking follows the sim clock: when the game is paused, nobody moves.
pub fn advance_movement(
    game_time: Res<GameTime>,
    real_time: Res<Time>,
    registry: Res<LocationRegistry>,
    mut characters: Query<(Entity, &Character, &mut Position, &WalkTarget)>,
    mut arrived: EventWriter<LocationArrived>,
    mut commands: Commands,
) {
    if game_time.paused {
        return;
    }
    let max_step = WALK_SPEED_UNITS_PER_SEC * real_time.delta_seconds();
    if max_step <= 0.0 {
        return;
    }

    for (entity, character, mut position, target) in characters.iter_mut() {
        let Some(goal) = registry.location(&target.location_id) else {
            continue;
        };
        let goal = Position::new(goal.position.x, goal.position.y, goal.position.z);
        let remaining = position.distance_xz(&goal);
        if remaining <= ARRIVE_EPSILON {
            continue;
        }
        position.step_toward(&goal, max_step);

        if position.distance_xz(&goal) <= ARRIVE_EPSILON {
            arrived.send(LocationArrived {
                character_id: character.id,
                location_id: target.location_id.clone(),
            });
            commands.entity(entity).remove::<WalkTarget>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::generation::{generate_npc, generate_player, test_rules};
    use crate::characters::traits::test_traits;
    use crate::simulation::location::{LocationRegistry, LOCATION_DATA_DIR};
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use std::time::Duration;

    fn test_character(id: u32) -> Character {
        let mut rng = StdRng::seed_from_u64(id as u64 + 10);
        generate_player(id, &mut rng, &test_rules(), &test_traits())
    }

    #[test]
    fn position_steps_toward_target_limited_by_max_step() {
        let mut position = Position::new(0.0, 0.0, 0.0);
        let target = Position::new(10.0, 0.0, 0.0);
        let moved = position.step_toward(&target, 2.0);
        assert!((moved - 2.0).abs() < 1e-4);
        assert!((position.x - 2.0).abs() < 1e-4);
        assert_eq!(position.distance_xz(&target), 8.0);
    }

    #[test]
    fn step_clamps_at_target() {
        let mut position = Position::new(0.0, 0.0, 0.0);
        let target = Position::new(1.0, 0.0, 1.0);
        let moved = position.step_toward(&target, 5.0);
        assert!(moved <= target.distance_xz(&Position::new(0.0, 0.0, 0.0)));
        assert!(position.distance_xz(&target) < 1e-4);
    }

    #[test]
    fn apply_path_requests_inserts_walk_target_for_live_character() {
        let registry = LocationRegistry::load_from_dir(LOCATION_DATA_DIR).expect("load");
        let mut app = App::new();
        app.add_event::<PathToLocation>()
            .add_event::<LocationArrived>()
            .insert_resource(registry)
            .add_systems(Update, apply_path_requests);
        app.world.spawn((test_character(1), Position::default()));
        app.world.spawn((test_character(2), Position::default()));

        app.world.send_event(PathToLocation {
            character_id: 2,
            location_id: "bar".to_string(),
        });
        app.update();

        let walk_targets = app
            .world
            .query::<(&crate::characters::character::Character, &WalkTarget)>()
            .iter(&app.world)
            .collect::<Vec<_>>();
        assert_eq!(walk_targets.len(), 1);
        assert_eq!(walk_targets[0].1.location_id, "bar");
    }

    #[test]
    fn unknown_location_or_character_is_ignored() {
        let registry = LocationRegistry::load_from_dir(LOCATION_DATA_DIR).expect("load");
        let mut app = App::new();
        app.add_event::<PathToLocation>()
            .add_event::<LocationArrived>()
            .insert_resource(registry)
            .add_systems(Update, apply_path_requests);
        app.world.spawn((test_character(1), Position::default()));

        app.world.send_event(PathToLocation {
            character_id: 99,
            location_id: "bar".to_string(),
        });
        app.world.send_event(PathToLocation {
            character_id: 1,
            location_id: "nope".to_string(),
        });
        app.update();

        let count = app
            .world
            .query::<&WalkTarget>()
            .iter(&app.world)
            .count();
        assert_eq!(count, 0);
    }

    #[test]
    fn player_move_intent_moves_only_the_player_and_respects_pause() {
        let rules = test_rules();
        let traits = test_traits();
        let mut rng = StdRng::seed_from_u64(11);

        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.init_resource::<GameTime>();
        app.add_event::<PlayerMoveIntent>();
        app.add_systems(Update, apply_player_move_intent);

        let player = generate_player(0, &mut rng, &rules, &traits);
        let npc = generate_npc(1, &mut rng, &rules, &traits);
        let player_entity = app
            .world
            .spawn((player, Position::new(0.0, 0.0, 0.0)))
            .id();
        let npc_entity = app
            .world
            .spawn((npc, Position::new(5.0, 0.0, 0.0)))
            .id();

        app.world
            .send_event(PlayerMoveIntent { dx: 1.0, dz: 0.0, run: false, scale: 1.0 });
        app.world
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(0.5));
        app.update();

        let player_position = *app.world.get::<Position>(player_entity).unwrap();
        let npc_position = *app.world.get::<Position>(npc_entity).unwrap();
        // 0.5s at the base speed, along +x.
        assert!((player_position.x - PLAYER_SPEED_UNITS_PER_SEC * 0.5).abs() < 1e-3);
        assert_eq!(player_position.z, 0.0);
        // The NPC is untouched by player input.
        assert_eq!(npc_position.x, 5.0);

        // Pausing the clock freezes the player even with a fresh intent.
        app.world.resource_mut::<GameTime>().pause();
        app.world
            .send_event(PlayerMoveIntent { dx: 0.0, dz: 1.0, run: true, scale: 1.0 });
        app.world
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(1.0));
        app.update();
        let paused_position = *app.world.get::<Position>(player_entity).unwrap();
        assert_eq!(paused_position.x, player_position.x);
        assert_eq!(paused_position.z, 0.0);
    }
}