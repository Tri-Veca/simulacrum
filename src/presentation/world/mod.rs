//! World rendering, entity spawning, and camera movement.

pub mod movement;
pub mod spawning;

use bevy::prelude::*;

use crate::simulation::state::GamePhase;

/// Spawns the greybox world and drives the camera and player.
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<movement::CameraMode>()
            .init_resource::<movement::PlayerFacing>()
            .init_resource::<movement::PlayerMotion>()
            .add_systems(Startup, (spawning::setup_greybox_town, spawning::load_player_model))
            .add_systems(
                Update,
                (
                    movement::toggle_camera_mode,
                    movement::camera_controller.run_if(in_state(GamePhase::Playing)),
                    movement::player_movement_input.run_if(in_state(GamePhase::Playing)),
                    movement::sync_player_motion.run_if(in_state(GamePhase::Playing)),
                    (
                        spawning::configure_player_model_materials,
                        spawning::attach_player_model,
                        spawning::sync_player_transform,
                        spawning::apply_player_appearance,
                        spawning::attach_player_animation,
                        spawning::drive_player_animation,
                        spawning::pause_player_animation,
                    )
                        .chain()
                        .run_if(in_state(GamePhase::Playing)),
                    spawning::sync_bean_visuals,
                    spawning::attach_bean_visuals,
                ),
            );
    }
}
