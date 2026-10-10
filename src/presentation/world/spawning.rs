//! Spawns the greybox town scene and attaches simple visuals to characters.
//!
//! The static town (ground, roads, railroad, buildings, trees) is pure
//! presentation. Bean visuals are attached to character entities that the
//! simulation owns; this module never creates or mutates character data.

use bevy::prelude::*;
use rand::Rng;

use crate::characters::character::Character;
use crate::presentation::world::movement::FreeCamera;
use crate::simulation::movement::Position;

/// Marker component for a rendered bean character.
#[derive(Component)]
pub struct Bean;

/// Radius of a bean capsule.
const BEAN_RADIUS: f32 = 0.35;

/// Height of a bean's cylindrical middle section (excluding hemispheres).
const BEAN_DEPTH: f32 = 0.9;

/// Total vertical extent of a bean capsule.
const BEAN_HEIGHT: f32 = BEAN_DEPTH + 2.0 * BEAN_RADIUS;

// Road and rail surface elevations (staggered to avoid z-fighting).
const ROAD_Y: f32 = 0.04;
const ROAD_THICKNESS: f32 = 0.08;
const RAIL_Y: f32 = 0.10;

// Palette shared across the town so the greybox stays visually coherent.
const GROUND_COLOR: Color = Color::rgb(0.36, 0.45, 0.31);
const ROAD_COLOR: Color = Color::rgb(0.16, 0.17, 0.19);
const RAIL_COLOR: Color = Color::rgb(0.42, 0.42, 0.45);
const TIE_COLOR: Color = Color::rgb(0.35, 0.25, 0.16);
const TRUNK_COLOR: Color = Color::rgb(0.35, 0.25, 0.16);
const CANOPY_COLOR: Color = Color::rgb(0.30, 0.32, 0.35);

/// Spawns a solid coloured box at `pos` (its centre) with size `size`.
fn add_box(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    size: Vec3,
    pos: Vec3,
    color: Color,
) {
    commands.spawn(PbrBundle {
        mesh: meshes.add(shape::Box::new(size.x, size.y, size.z).into()),
        material: materials.add(color.into()),
        transform: Transform::from_translation(pos),
        ..default()
    });
}

/// Spawns a road running east–west (`x`) with its top surface near `z`.
///
/// `z` is the road's centre line; `from_x`/`to_x` bound it, `width` is the
/// lateral extent along the z axis.
#[allow(clippy::too_many_arguments)]
fn add_road_x(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    from_x: f32,
    to_x: f32,
    z: f32,
    width: f32,
) {
    add_box(
        commands,
        meshes,
        materials,
        Vec3::new((to_x - from_x).abs(), ROAD_THICKNESS, width),
        Vec3::new((from_x + to_x) / 2.0, ROAD_Y, z),
        ROAD_COLOR,
    );
}

/// Spawns a road running north–south (`z`) with its centre line near `x`.
#[allow(clippy::too_many_arguments)]
fn add_road_z(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    from_z: f32,
    to_z: f32,
    x: f32,
    width: f32,
) {
    add_box(
        commands,
        meshes,
        materials,
        Vec3::new(width, ROAD_THICKNESS, (to_z - from_z).abs()),
        Vec3::new(x, ROAD_Y, (from_z + to_z) / 2.0),
        ROAD_COLOR,
    );
}

/// Spawns a simple greybox building: a wall box plus a slightly larger flat roof.
fn add_building(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    pos: Vec3,
    width: f32,
    height: f32,
    depth: f32,
    wall: Color,
    roof: Color,
) {
    add_box(
        commands,
        meshes,
        materials,
        Vec3::new(width, height, depth),
        pos,
        wall,
    );
    let roof_y = pos.y + height / 2.0 + 0.15;
    add_box(
        commands,
        meshes,
        materials,
        Vec3::new(width + 0.6, 0.3, depth + 0.6),
        Vec3::new(pos.x, roof_y, pos.z),
        roof,
    );
}

/// Spawns a railroad track running north–south: two rails and evenly spaced ties.
fn add_railroad(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    x: f32,
    from_z: f32,
    to_z: f32,
) {
    const GAUGE: f32 = 1.4;
    const TIE_SPACING: f32 = 3.0;
    const TIE_LENGTH: f32 = 2.2;

    let length = to_z - from_z;
    let center = (from_z + to_z) / 2.0;
    for offset in [-GAUGE / 2.0, GAUGE / 2.0] {
        add_box(
            commands,
            meshes,
            materials,
            Vec3::new(0.15, 0.12, length),
            Vec3::new(x + offset, RAIL_Y, center),
            RAIL_COLOR,
        );
    }
    let mut z = from_z;
    while z < to_z {
        add_box(
            commands,
            meshes,
            materials,
            Vec3::new(TIE_LENGTH, 0.06, 0.35),
            Vec3::new(x, ROAD_Y + 0.02, z),
            TIE_COLOR,
        );
        z += TIE_SPACING;
    }
}

/// Spawns a simple greybox tree: a trunk cylinder and a leafy sphere.
fn add_tree(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    pos: Vec3,
) {
    commands.spawn(PbrBundle {
        mesh: meshes.add(shape::Cylinder { radius: 0.25, height: 1.6, ..default() }.into()),
        material: materials.add(TRUNK_COLOR.into()),
        transform: Transform::from_translation(pos + Vec3::new(0.0, 0.8, 0.0)),
        ..default()
    });
    commands.spawn(PbrBundle {
        mesh: meshes.add(shape::UVSphere { radius: 1.2, ..default() }.into()),
        material: materials.add(Color::rgb(0.25, 0.45, 0.22).into()),
        transform: Transform::from_translation(pos + Vec3::new(0.0, 2.3, 0.0)),
        ..default()
    });
}

/// Builds the greybox town: ground, road grid, railroad, and buildings.
pub fn setup_greybox_town(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(AmbientLight {
        color: Color::WHITE,
        brightness: 0.4,
    });

    // Broad rural ground plane.
    commands.spawn(PbrBundle {
        mesh: meshes.add(shape::Plane::from_size(240.0).into()),
        material: materials.add(GROUND_COLOR.into()),
        ..default()
    });

    // ---- Road grid -------------------------------------------------------

    // Main Street: the downtown drag, running east–west.
    add_road_x(&mut commands, &mut meshes, &mut materials, -90.0, 90.0, 20.0, 8.0);
    // Center Street: straight north/south through the middle of town.
    add_road_z(&mut commands, &mut meshes, &mut materials, -40.0, 60.0, 0.0, 8.0);
    // West Street and East Street flank the strip.
    add_road_z(&mut commands, &mut meshes, &mut materials, 0.0, 60.0, -40.0, 6.0);
    add_road_z(&mut commands, &mut meshes, &mut materials, -20.0, 60.0, 48.0, 6.0);
    // Trailer Park Lane: the residential spur off Main Street.
    add_road_x(&mut commands, &mut meshes, &mut materials, -60.0, 20.0, 58.0, 5.0);
    // North Road: serves the double-wide lots.
    add_road_x(&mut commands, &mut meshes, &mut materials, -10.0, 50.0, 80.0, 6.0);
    // West approach road.
    add_road_x(&mut commands, &mut meshes, &mut materials, -90.0, -40.0, -10.0, 6.0);

    // ---- Railroad --------------------------------------------------------
    // North–south line that grade-crosses Main Street at x = 55.
    add_railroad(&mut commands, &mut meshes, &mut materials, 55.0, -80.0, 80.0);
    // Simple crossing gate posts on both sides of the Main Street crossing.
    for x in [52.6, 57.4] {
        add_box(
            &mut commands,
            &mut meshes,
            &mut materials,
            Vec3::new(0.3, 1.5, 0.3),
            Vec3::new(x, 0.75, 20.0),
            Color::rgb(0.80, 0.70, 0.20),
        );
    }

    // ---- Commercial row (Main Street north side) -------------------------
    // Bar.
    add_building(
        &mut commands,
        &mut meshes,
        &mut materials,
        Vec3::new(-38.0, 2.5, 30.0),
        12.0,
        5.0,
        10.0,
        Color::rgb(0.35, 0.30, 0.32),
        Color::rgb(0.25, 0.22, 0.25),
    );
    // Barbershop.
    add_building(
        &mut commands,
        &mut meshes,
        &mut materials,
        Vec3::new(-20.0, 2.0, 30.0),
        8.0,
        4.0,
        8.0,
        Color::rgb(0.80, 0.25, 0.20),
        Color::rgb(0.45, 0.20, 0.18),
    );
    // Ice cream shop.
    add_building(
        &mut commands,
        &mut meshes,
        &mut materials,
        Vec3::new(-6.0, 2.0, 30.0),
        8.0,
        4.0,
        8.0,
        Color::rgb(0.85, 0.75, 0.90),
        Color::rgb(0.65, 0.52, 0.70),
    );
    // Small gym.
    add_building(
        &mut commands,
        &mut meshes,
        &mut materials,
        Vec3::new(14.0, 2.5, 30.0),
        14.0,
        5.0,
        10.0,
        Color::rgb(0.30, 0.42, 0.55),
        Color::rgb(0.24, 0.33, 0.44),
    );
    // Gas station: office, pump canopy, and islands.
    add_building(
        &mut commands,
        &mut meshes,
        &mut materials,
        Vec3::new(38.0, 2.0, 33.0),
        10.0,
        4.0,
        7.0,
        Color::rgb(0.75, 0.75, 0.78),
        Color::rgb(0.50, 0.50, 0.53),
    );
    let canopy = Vec3::new(38.0, 3.0, 29.5);
    add_box(
        &mut commands,
        &mut meshes,
        &mut materials,
        Vec3::new(14.0, 0.4, 8.0),
        canopy,
        CANOPY_COLOR,
    );
    for (px, pz) in [(31.0, 25.5), (45.0, 25.5), (31.0, 33.5), (45.0, 33.5)] {
        add_box(
            &mut commands,
            &mut meshes,
            &mut materials,
            Vec3::new(0.25, 3.0, 0.25),
            Vec3::new(px, 1.5, pz),
            CANOPY_COLOR,
        );
    }
    for px in [33.0, 37.0, 41.0] {
        add_box(
            &mut commands,
            &mut meshes,
            &mut materials,
            Vec3::new(0.8, 0.9, 0.5),
            Vec3::new(px, 0.45, 27.0),
            Color::rgb(0.55, 0.15, 0.15),
        );
    }

    // ---- Residential: trailer park --------------------------------------
    let single_wide = Color::rgb(0.78, 0.80, 0.85);
    let single_roof = Color::rgb(0.45, 0.45, 0.48);
    // Single wides, south of Trailer Park Lane.
    for (x, z) in [(-52.0, 50.0), (-30.0, 50.0), (-10.0, 52.0)] {
        add_building(
            &mut commands,
            &mut meshes,
            &mut materials,
            Vec3::new(x, 1.5, z),
            12.0,
            3.0,
            3.0,
            single_wide,
            single_roof,
        );
    }
    // Single wides, north of Trailer Park Lane.
    for (x, z) in [(-46.0, 64.0), (-24.0, 64.0)] {
        add_building(
            &mut commands,
            &mut meshes,
            &mut materials,
            Vec3::new(x, 1.5, z),
            12.0,
            3.0,
            3.0,
            single_wide,
            single_roof,
        );
    }
    // Double wides, further north.
    let double_wide = Color::rgb(0.68, 0.78, 0.70);
    let double_roof = Color::rgb(0.42, 0.40, 0.38);
    for (x, z) in [(-48.0, 71.0), (-22.0, 73.0), (4.0, 71.0), (22.0, 71.0)] {
        add_building(
            &mut commands,
            &mut meshes,
            &mut materials,
            Vec3::new(x, 1.5, z),
            12.0,
            3.0,
            6.0,
            double_wide,
            double_roof,
        );
    }

    // ---- Industrial ------------------------------------------------------
    // Warehouse set just east of the rail line, its own little spur.
    add_road_x(&mut commands, &mut meshes, &mut materials, 60.0, 92.0, 40.0, 5.0);
    add_building(
        &mut commands,
        &mut meshes,
        &mut materials,
        Vec3::new(75.0, 4.0, 30.0),
        30.0,
        8.0,
        16.0,
        Color::rgb(0.55, 0.52, 0.48),
        Color::rgb(0.35, 0.33, 0.31),
    );

    // ---- Trees sprinkled around parcels and back yards ------------------
    for (x, z) in [
        (-10.0, 40.0),
        (8.0, 44.0),
        (24.0, 46.0),
        (-66.0, 15.0),
        (30.0, 12.0),
        (85.0, 12.0),
        (0.0, 0.0),
        (80.0, 55.0),
        (-62.0, 60.0),
        (34.0, 84.0),
    ] {
        add_tree(&mut commands, &mut meshes, &mut materials, Vec3::new(x, 0.0, z));
    }

    // Sun.
    commands.spawn(DirectionalLightBundle {
        transform: Transform::from_xyz(60.0, 80.0, 40.0).looking_at(Vec3::ZERO, Vec3::Y),
        ..default()
    });

    // Free third-person camera, pulled back to frame the strip.
    commands.spawn((
        Camera3dBundle {
            transform: Transform::from_xyz(0.0, 30.0, 80.0).looking_at(Vec3::new(0.0, 0.0, 30.0), Vec3::Y),
            ..default()
        },
        FreeCamera::default(),
    ));
}

/// Attaches a capsule "bean" visual to every character the simulation spawned.
///
/// Bean placement is not random layout: the visual is placed at the character's
/// authoritative [`Position`] and kept in sync each frame by
/// [`sync_bean_visuals`]. This module never creates or mutates character data.
pub fn attach_bean_visuals(
    mut commands: Commands,
    characters: Query<(Entity, &Character, &Position), Without<Bean>>,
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
    for (entity, _character, position) in &characters {
        let color = Color::hsl(rng.gen_range(0.0..360.0), 0.6, 0.55);
        commands.entity(entity).insert((
            PbrBundle {
                mesh: bean_mesh.clone(),
                material: materials.add(color.into()),
                transform: Transform::from_xyz(position.x, BEAN_HEIGHT / 2.0, position.z),
                ..default()
            },
            Bean,
        ));
    }
}

/// Mirrors each bean's visual onto its authoritative [`Position`] (y is the
/// capsule's mid-height so it sits on the ground).
pub fn sync_bean_visuals(
    mut beans: Query<(&Position, &mut Transform), With<Bean>>,
) {
    for (position, mut transform) in &mut beans {
        transform.translation = Vec3::new(position.x, BEAN_HEIGHT / 2.0, position.z);
    }
}