//! World rendering, entity spawning, and camera movement.

pub mod movement;
pub mod spawning;

use bevy::prelude::*;

/// Spawns the greybox world and drives the camera.
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        // Visuals attach in `PostStartup` so the simulation's deferred character
        // spawns have been applied to the world first.
        app.add_systems(Startup, spawning::setup_greybox_town)
            .add_systems(PostStartup, spawning::attach_bean_visuals)
            .add_systems(
                Update,
                (movement::free_camera_controller, spawning::sync_bean_visuals),
            );
    }
}
