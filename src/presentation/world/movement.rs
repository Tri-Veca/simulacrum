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
use crate::simulation::movement::{
    PlayerMoveIntent, PlayerVelocity, Position, PLAYER_RUN_SPEED_UNITS_PER_SEC,
    PLAYER_SPEED_UNITS_PER_SEC,
};
use crate::simulation::state::GamePhase;
use crate::simulation::time::GameTime;

/// How far behind the player the follow camera sits.
const FOLLOW_DISTANCE: f32 = 8.0;
/// Where the follow camera looks, above the player's feet.
const FOLLOW_LOOK_HEIGHT: f32 = 1.2;
/// Camera follow smoothing rate (higher = snappier).
const CAMERA_SMOOTH: f32 = 6.0;
/// How far ahead of the player's velocity the camera looks (seconds).
const CAMERA_LOOK_AHEAD: f32 = 0.12;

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
            pitch: -0.35,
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
    players: Query<(&Character, &Position, Option<&PlayerVelocity>)>,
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
            let Some((_, position, velocity)) = players
                .iter()
                .find(|(character, _, _)| character.kind == CharacterKind::Player)
            else {
                return;
            };

            let look = velocity
                .map(|velocity| velocity.0 * CAMERA_LOOK_AHEAD)
                .unwrap_or(Vec2::ZERO);
            let rotation = Quat::from_euler(EulerRot::YXZ, camera.yaw, camera.pitch, 0.0);
            let forward = rotation * Vec3::NEG_Z;
            let target = Vec3::new(
                position.x + look.x,
                position.y + FOLLOW_LOOK_HEIGHT,
                position.z + look.y,
            );
            let desired = target - forward * FOLLOW_DISTANCE;
            let smooth = 1.0 - (-CAMERA_SMOOTH * time.delta_seconds()).exp();
            transform.translation = transform.translation.lerp(desired, smooth);
            transform.rotation = transform.rotation.slerp(rotation, smooth);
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
    mut intents: EventWriter<PlayerMoveIntent>,
    mut facing: ResMut<PlayerFacing>,
    mut exhausted: Local<bool>,
) {
    if *phase.get() != GamePhase::Playing || player_input.active || game_time.paused {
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
        // No intent: the simulation decelerates the player to a stop.
        return;
    }

    let run = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    facing.0 = direction.x.atan2(direction.y);
    intents.send(PlayerMoveIntent {
        dx: direction.x,
        dz: direction.y,
        run,
    });
}

/// Derives the animation state from the player's authoritative velocity, so the
/// walk/run clip keeps playing while the player glides to a stop.
pub fn sync_player_motion(
    game_time: Res<GameTime>,
    players: Query<(&Character, &PlayerVelocity)>,
    mut motion: ResMut<PlayerMotion>,
) {
    if game_time.paused {
        motion.moving = false;
        motion.running = false;
        return;
    }
    let speed = players
        .iter()
        .find(|(character, _)| character.kind == CharacterKind::Player)
        .map(|(_, velocity)| velocity.0.length())
        .unwrap_or(0.0);
    let moving = speed > 0.15;
    let running = speed > (PLAYER_SPEED_UNITS_PER_SEC + PLAYER_RUN_SPEED_UNITS_PER_SEC) * 0.5;
    if motion.moving != moving {
        motion.moving = moving;
    }
    if motion.running != running {
        motion.running = running;
    }
}
