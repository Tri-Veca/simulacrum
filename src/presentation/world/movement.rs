//! Camera and player controller.
//!
//! Two presentation behaviours share one camera entity:
//!
//! - **Follow** (default): a third-person orbit camera locks onto the player.
//!   WASD sends [`PlayerMoveIntent`] events to the simulation, which owns the
//!   authoritative [`Position`] (ADR 0001) — this module never writes it.
//! - **Free**: the original debug fly-camera, kept for inspection.
//!
//! `F3` toggles between them. Movement and camera input are suspended while the
//! player is typing a chat message.

use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::window::CursorGrabMode;

use crate::characters::character::{Character, CharacterKind};
use crate::presentation::ui::dialogue::PlayerInput;
use crate::presentation::ui::game_hud::PlayerStats;
use crate::simulation::movement::{PlayerMoveIntent, Position};
use crate::simulation::state::GamePhase;
use crate::simulation::time::GameTime;

/// How far behind the player the follow camera sits (Skate-like, close).
const FOLLOW_DISTANCE: f32 = 3.5;
/// Where the follow camera looks, above the player's feet.
const FOLLOW_LOOK_HEIGHT: f32 = 1.0;
/// How quickly the character turns to face its movement direction.
const TURN_SMOOTH: f32 = 24.0;
/// How long the player eases to a stop when stamina runs out.
const EXHAUST_STOP_TIME: f32 = 0.9;

/// Shortest-path angle interpolation, so turning across the ±π seam is smooth.
fn lerp_angle(from: f32, to: f32, t: f32) -> f32 {
    let delta = (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    from + delta * t
}

/// Which camera behaviour is active.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraMode {
    /// Third-person camera locked to the player.
    #[default]
    Follow,
    /// Free-flying debug camera.
    Free,
}

/// The player's facing yaw in radians, derived from movement input.
///
/// Presentation-only: rotates the player's visual. Defaults to facing away from
/// the follow camera (which sits behind the player at +Z), since MakeHuman
/// characters are authored facing +Z.
#[derive(Resource, Debug, Clone, Copy)]
pub struct PlayerFacing(pub f32);

impl Default for PlayerFacing {
    fn default() -> Self {
        Self(std::f32::consts::PI)
    }
}

/// Marks the free-flying greybox camera and stores its orientation.
#[derive(Component)]
pub struct FreeCamera {
    /// Rotation around the world Y axis, in radians.
    pub yaw: f32,
    /// Rotation around the local X axis, in radians.
    pub pitch: f32,
    /// Base movement speed in units per second.
    pub speed: f32,
    /// Mouse look sensitivity.
    pub sensitivity: f32,
}

impl Default for FreeCamera {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: -0.22,
            speed: 8.0,
            sensitivity: 0.003,
        }
    }
}

/// Toggles between the follow and free cameras with `F3`.
pub fn toggle_camera_mode(keys: Res<Input<KeyCode>>, mut mode: ResMut<CameraMode>) {
    if keys.just_pressed(KeyCode::F3) {
        *mode = match *mode {
            CameraMode::Follow => CameraMode::Free,
            CameraMode::Free => CameraMode::Follow,
        };
    }
}

/// Drives the camera: mouse-look, then either fly (free) or orbit (follow).
#[allow(clippy::too_many_arguments)]
pub fn camera_controller(
    mode: Res<CameraMode>,
    player_input: Res<PlayerInput>,
    mouse_buttons: Res<Input<MouseButton>>,
    mut mouse_motion: EventReader<MouseMotion>,
    keys: Res<Input<KeyCode>>,
    time: Res<Time>,
    players: Query<(&Character, &Position)>,
    mut windows: Query<&mut Window>,
    mut cameras: Query<(&mut Transform, &mut FreeCamera)>,
) {
    // Suspend camera control while the player is typing a message.
    if player_input.active {
        mouse_motion.clear();
        return;
    }

    let Ok((mut transform, mut camera)) = cameras.get_single_mut() else {
        return;
    };

    // Only capture the cursor while the player is actively looking around.
    if let Ok(mut window) = windows.get_single_mut() {
        if mouse_buttons.just_pressed(MouseButton::Right) {
            window.cursor.grab_mode = CursorGrabMode::Locked;
            window.cursor.visible = false;
        } else if mouse_buttons.just_released(MouseButton::Right) {
            window.cursor.grab_mode = CursorGrabMode::None;
            window.cursor.visible = true;
        }
    }

    if mouse_buttons.pressed(MouseButton::Right) {
        for event in mouse_motion.read() {
            camera.yaw -= event.delta.x * camera.sensitivity;
            camera.pitch = (camera.pitch - event.delta.y * camera.sensitivity).clamp(-1.54, 1.54);
        }
    } else {
        mouse_motion.clear();
    }

    match *mode {
        CameraMode::Free => {
            transform.rotation = Quat::from_euler(EulerRot::YXZ, camera.yaw, camera.pitch, 0.0);

            let forward = transform.rotation * Vec3::NEG_Z;
            let right = transform.rotation * Vec3::X;
            let mut direction = Vec3::ZERO;
            if keys.pressed(KeyCode::W) {
                direction += forward;
            }
            if keys.pressed(KeyCode::S) {
                direction -= forward;
            }
            if keys.pressed(KeyCode::D) {
                direction += right;
            }
            if keys.pressed(KeyCode::A) {
                direction -= right;
            }
            if keys.pressed(KeyCode::Space) {
                direction += Vec3::Y;
            }
            if keys.pressed(KeyCode::ControlLeft) {
                direction -= Vec3::Y;
            }

            if direction != Vec3::ZERO {
                let mut speed = camera.speed;
                if keys.pressed(KeyCode::ShiftLeft) {
                    speed *= 3.0;
                }
                transform.translation += direction.normalize() * speed * time.delta_seconds();
            }
        }
        CameraMode::Follow => {
            let Some((_, position)) = players
                .iter()
                .find(|(character, _)| character.kind == CharacterKind::Player)
            else {
                return;
            };

            let rotation = Quat::from_euler(EulerRot::YXZ, camera.yaw, camera.pitch, 0.0);
            let forward = rotation * Vec3::NEG_Z;
            let target = Vec3::new(position.x, position.y + FOLLOW_LOOK_HEIGHT, position.z);
            // Direct follow: the camera never lags behind or "pulls back".
            transform.translation = target - forward * FOLLOW_DISTANCE;
            transform.rotation = rotation;
        }
    }
}

/// Whether the player is currently moving/sprinting. Presentation-owned; drives
/// which locomotion clip plays.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct PlayerMotion {
    pub moving: bool,
    pub running: bool,
}

/// Reads WASD (camera-relative) and sends the player's movement intent.
pub fn player_movement_input(
    phase: Res<State<GamePhase>>,
    player_input: Res<PlayerInput>,
    keys: Res<Input<KeyCode>>,
    camera: Query<&FreeCamera>,
    stats: Res<PlayerStats>,
    game_time: Res<GameTime>,
    time: Res<Time>,
    mut intents: EventWriter<PlayerMoveIntent>,
    mut facing: ResMut<PlayerFacing>,
    mut motion: ResMut<PlayerMotion>,
    mut exhausted: Local<bool>,
    mut last_dir: Local<Vec2>,
    mut stop_timer: Local<f32>,
    mut was_running: Local<bool>,
) {
    if *phase.get() != GamePhase::Playing || player_input.active || game_time.paused {
        motion.moving = false;
        motion.running = false;
        *stop_timer = 0.0;
        return;
    }

    // Stamina exhaustion: the player stops moving until it recovers past a small
    // threshold (hysteresis prevents stuttering at exactly zero).
    if stats.stamina <= 0.001 {
        *exhausted = true;
    }
    if stats.stamina >= 0.1 {
        *exhausted = false;
    }

    if *exhausted {
        // Releasing the movement keys cancels the glide immediately, so the
        // player never keeps running on their own after letting go.
        let holding = keys.pressed(KeyCode::W)
            || keys.pressed(KeyCode::A)
            || keys.pressed(KeyCode::S)
            || keys.pressed(KeyCode::D);
        if !holding {
            motion.moving = false;
            motion.running = false;
            *stop_timer = 0.0;
            *last_dir = Vec2::ZERO;
            return;
        }

        // Ease to a stop from the speed the player was already at (a sprint keeps
        // its speed longer), over a longer curve instead of snapping.
        if *stop_timer <= 0.0 && last_dir.length_squared() > 0.0 {
            *stop_timer = EXHAUST_STOP_TIME;
        }
        if *stop_timer > 0.0 {
            *stop_timer = (*stop_timer - time.delta_seconds()).max(0.0);
            let scale = *stop_timer / EXHAUST_STOP_TIME;
            motion.moving = true;
            motion.running = *was_running && scale > 0.5;
            intents.send(PlayerMoveIntent {
                dx: last_dir.x,
                dz: last_dir.y,
                run: *was_running,
                scale,
            });
        } else {
            motion.moving = false;
            motion.running = false;
            // Clear so the glide does not restart.
            *last_dir = Vec2::ZERO;
        }
        return;
    }

    let yaw = camera.get_single().map(|camera| camera.yaw).unwrap_or(0.0);
    // The camera's forward on the ground plane: -Z rotated by yaw.
    let forward = Vec2::new(-yaw.sin(), -yaw.cos());
    let right = Vec2::new(-forward.y, forward.x);

    let mut direction = Vec2::ZERO;
    if keys.pressed(KeyCode::W) {
        direction += forward;
    }
    if keys.pressed(KeyCode::S) {
        direction -= forward;
    }
    if keys.pressed(KeyCode::D) {
        direction += right;
    }
    if keys.pressed(KeyCode::A) {
        direction -= right;
    }

    if direction.length_squared() <= f32::EPSILON {
        motion.moving = false;
        motion.running = false;
        *stop_timer = 0.0;
        return;
    }

    let run = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    motion.moving = true;
    motion.running = run;
    *last_dir = direction;
    *stop_timer = 0.0;
    *was_running = run;
    // Turn smoothly toward the movement direction instead of snapping.
    let target_yaw = direction.x.atan2(direction.y);
    let turn = 1.0 - (-TURN_SMOOTH * time.delta_seconds()).exp();
    facing.0 = lerp_angle(facing.0, target_yaw, turn);
    intents.send(PlayerMoveIntent {
        dx: direction.x,
        dz: direction.y,
        run,
        scale: 1.0,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn read_intents(app: &App) -> Vec<PlayerMoveIntent> {
        let events = app.world.resource::<Events<PlayerMoveIntent>>();
        let mut reader = events.get_reader();
        reader.read(events).copied().collect()
    }

    #[test]
    fn exhaustion_eases_to_a_stop() {
        let mut app = App::new();
        app.add_state::<GamePhase>()
            .init_resource::<PlayerInput>()
            .init_resource::<PlayerStats>()
            .init_resource::<GameTime>()
            .init_resource::<Input<KeyCode>>()
            .init_resource::<PlayerMotion>()
            .init_resource::<PlayerFacing>()
            .init_resource::<Time>()
            .add_event::<PlayerMoveIntent>()
            .add_systems(Update, player_movement_input);

        // Enter Playing.
        app.world
            .resource_mut::<NextState<GamePhase>>()
            .set(GamePhase::Playing);
        app.update();

        // Sprinting with stamina: a full-speed run intent.
        app.world
            .resource_mut::<Input<KeyCode>>()
            .press(KeyCode::W);
        app.world
            .resource_mut::<Input<KeyCode>>()
            .press(KeyCode::ShiftLeft);
        app.world
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(1.0 / 60.0));
        app.update();
        let last = *read_intents(&app).last().unwrap();
        assert!((last.scale - 1.0).abs() < 1e-6);
        assert!(last.run);

        // Stamina runs out: the next intent is a decaying glide, not a hard stop.
        app.world.resource_mut::<PlayerStats>().stamina = 0.0;
        app.world
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(1.0 / 60.0));
        app.update();
        let last = *read_intents(&app).last().unwrap();
        assert!(
            last.scale > 0.0 && last.scale < 1.0,
            "expected a partial-speed glide, got {}",
            last.scale
        );
        assert!(last.run, "the glide should preserve the sprint speed");
    }
}
