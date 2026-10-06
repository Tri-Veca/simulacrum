//! Spawns the v0.1 greybox scene and attaches simple visuals to characters.
//!
//! The static scene (ground, walls, lights, camera) is pure presentation. Bean
//! visuals are attached to character entities that the simulation owns; this
//! module never creates or mutates character data.

use bevy::prelude::*;
use rand::Rng;

use crate::characters::character::Character;
use crate::presentation::world::movement::FreeCamera;

/// Marker component for a rendered bean character.
#[derive(Component)]
pub struct Bean;

/// Side length of the square greybox room.
const ROOM_SIZE: f32 = 20.0;

/// Height of the room walls.
const WALL_HEIGHT: f32 = 4.0;

/// Radius of a bean capsule.
const BEAN_RADIUS: f32 = 0.35;

/// Height of a bean's cylindrical middle section (excluding hemispheres).
const BEAN_DEPTH: f32 = 0.9;

/// Total vertical extent of a bean capsule.
const BEAN_HEIGHT: f32 = BEAN_DEPTH + 2.0 * BEAN_RADIUS;

/// Builds the static greybox scene: ground, walls, light, and camera.
pub fn setup_greybox_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(AmbientLight {
        color: Color::WHITE,
        brightness: 0.4,
    });

    // Flat ground.
    commands.spawn(PbrBundle {
        mesh: meshes.add(shape::Plane::from_size(60.0).into()),
        material: materials.add(Color::rgb(0.28, 0.42, 0.28).into()),
        ..default()
    });

    // Four walls forming a simple room.
    let half = ROOM_SIZE / 2.0;
    let wall_mesh = meshes.add(shape::Box::new(ROOM_SIZE, WALL_HEIGHT, 0.4).into());
    let wall_material = materials.add(Color::rgb(0.72, 0.72, 0.78).into());
    let walls = [
        (Vec3::new(0.0, WALL_HEIGHT / 2.0, -half), 0.0),
        (Vec3::new(0.0, WALL_HEIGHT / 2.0, half), 0.0),
        (
            Vec3::new(-half, WALL_HEIGHT / 2.0, 0.0),
            std::f32::consts::FRAC_PI_2,
        ),
        (
            Vec3::new(half, WALL_HEIGHT / 2.0, 0.0),
            std::f32::consts::FRAC_PI_2,
        ),
    ];
    for (translation, yaw) in walls {
        commands.spawn(PbrBundle {
            mesh: wall_mesh.clone(),
            material: wall_material.clone(),
            transform: Transform::from_translation(translation)
                .with_rotation(Quat::from_rotation_y(yaw)),
            ..default()
        });
    }

    // Sun.
    commands.spawn(DirectionalLightBundle {
        transform: Transform::from_xyz(20.0, 40.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
        ..default()
    });

    // Free third-person camera.
    commands.spawn((
        Camera3dBundle {
            transform: Transform::from_xyz(0.0, 6.0, 14.0).looking_at(Vec3::ZERO, Vec3::Y),
            ..default()
        },
        FreeCamera::default(),
    ));
}

/// Attaches a capsule "bean" visual to every character the simulation spawned.
///
/// Positions are presentation-only layout choices for the greybox prototype.
pub fn attach_bean_visuals(
    mut commands: Commands,
    characters: Query<Entity, (With<Character>, Without<Bean>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let bean_mesh = meshes.add(
        shape::Capsule {
            radius: BEAN_RADIUS,
            depth: BEAN_DEPTH,
            ..default()
        }
        .into(),
    );

    let mut rng = rand::thread_rng();
    let spawn_range = ROOM_SIZE / 2.0 - 1.0;
    for entity in &characters {
        let x = rng.gen_range(-spawn_range..spawn_range);
        let z = rng.gen_range(-spawn_range..spawn_range);
        let color = Color::hsl(rng.gen_range(0.0..360.0), 0.6, 0.55);
        commands.entity(entity).insert((
            PbrBundle {
                mesh: bean_mesh.clone(),
                material: materials.add(color.into()),
                transform: Transform::from_xyz(x, BEAN_HEIGHT / 2.0, z),
                ..default()
            },
            Bean,
        ));
    }
}
