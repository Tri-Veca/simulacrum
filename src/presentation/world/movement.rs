//! Free third-person camera: WASD to move, right mouse button to look.

use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::window::CursorGrabMode;

use crate::presentation::ui::dialogue::PlayerInput;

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

/// Moves and rotates the free camera based on keyboard and mouse input.
pub fn free_camera_controller(
    player_input: Res<PlayerInput>,
    mouse_buttons: Res<Input<MouseButton>>,
    mut mouse_motion: EventReader<MouseMotion>,
    keys: Res<Input<KeyCode>>,
    time: Res<Time>,
    mut windows: Query<&mut Window>,
    mut cameras: Query<(&mut Transform, &mut FreeCamera)>,
) {
    // Suspend camera control while the player is typing a message.
    if player_input.active {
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
            camera.pitch =
                (camera.pitch - event.delta.y * camera.sensitivity).clamp(-1.54, 1.54);
        }
        transform.rotation = Quat::from_euler(EulerRot::YXZ, camera.yaw, camera.pitch, 0.0);
    } else {
        mouse_motion.clear();
    }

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
