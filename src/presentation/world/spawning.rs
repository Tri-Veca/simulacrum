//! Spawns the greybox town scene and attaches simple visuals to characters.
//!
//! The static town (ground, roads, railroad, buildings, trees) is pure
//! presentation. Bean visuals are attached to character entities that the
//! simulation owns; this module never creates or mutates character data.

use bevy::animation::RepeatAnimation;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::prelude::*;
use bevy::render::mesh::VertexAttributeValues;
use rand::Rng;

use crate::characters::character::{Character, CharacterKind};
use crate::presentation::customization::{
    apply_customization_materials, apply_mesh_visibility, customization_mesh_rules,
    customization_scale, CustomizationCatalog,
};
use crate::presentation::preview::{configure_human_materials, pick_clip};
use crate::presentation::world::movement::{FreeCamera, PlayerFacing, PlayerMotion};
use crate::simulation::movement::Position;
use crate::simulation::state::PlayerCreation;
use crate::simulation::time::GameTime;

/// The in-game player model: the T-pose export with retargeted animations and
/// every style variant (hair, clothes, shoes) on one rig.
pub const PLAYER_MODEL_PATH: &str = "characters/Basic_Human_with_items_anims_rsized.glb";

/// How far (world units) to raise the player model so the shoes clear the ground.
pub const PLAYER_Y_OFFSET: f32 = 0.12;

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
            transform: Transform::from_xyz(0.0, 30.0, 80.0)
                .looking_at(Vec3::new(0.0, 0.0, 30.0), Vec3::Y),
            // Wide, low, close third-person view (Skate-like).
            projection: PerspectiveProjection {
                fov: 65.0_f32.to_radians(),
                ..default()
            }
            .into(),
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
    for (entity, character, position) in &characters {
        // The player is drawn as the full MakeHuman model, not a capsule.
        if character.kind == CharacterKind::Player {
            continue;
        }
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
/// capsule's mid-height so it sits on the ground) and turns the player's bean to
/// face its movement direction.
pub fn sync_bean_visuals(
    facing: Res<PlayerFacing>,
    mut beans: Query<(&Character, &Position, &mut Transform), With<Bean>>,
) {
    for (character, position, mut transform) in &mut beans {
        transform.translation = Vec3::new(position.x, BEAN_HEIGHT / 2.0, position.z);
        if character.kind == CharacterKind::Player {
            transform.rotation = Quat::from_rotation_y(facing.0);
        }
    }
}

/// Marker for the spawned player-model scene entity (the glTF scene container).
#[derive(Component)]
pub struct PlayerModelScene;

/// Set on the scene container once we have looked for the animation root.
#[derive(Component)]
pub struct PlayerAnimationAttached;

/// Marker for the entity that carries the player's `AnimationPlayer`.
#[derive(Component)]
pub struct PlayerModelAnimation;

/// Marks the player entity that carries the full character model.
#[derive(Component)]
pub struct PlayerModel;

/// The loaded base-mesh glTF used for the player's in-world model.
#[derive(Resource, Default)]
pub struct PlayerModelAssets {
    pub gltf: Option<Handle<Gltf>>,
    pub configured: bool,
}

/// Starts loading the shared player model.
pub fn load_player_model(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(PlayerModelAssets {
        gltf: Some(asset_server.load(PLAYER_MODEL_PATH)),
        configured: false,
    });
}

/// Normalises the player model's materials once the glTF has loaded.
pub fn configure_player_model_materials(
    mut assets: ResMut<PlayerModelAssets>,
    gltf_assets: Res<Assets<Gltf>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if assets.configured {
        return;
    }
    let Some(handle) = assets.gltf.clone() else {
        return;
    };
    let Some(gltf) = gltf_assets.get(&handle) else {
        return;
    };
    configure_human_materials(&mut materials, gltf);
    assets.configured = true;
}

/// Re-skins the shoe meshes to match the body's foot weights.
///
/// The export weights the shoes heavily to the calf and only lightly to the
/// foot, so the shoe lags behind the foot during animation and the body foot
/// pokes through the upper. For each shoe vertex we copy the skin weights of
/// the nearest body-foot vertex, so the shoe deforms exactly with the foot.
pub fn fix_shoe_meshes(
    assets: Res<PlayerModelAssets>,
    gltf_assets: Res<Assets<Gltf>>,
    nodes: Res<Assets<GltfNode>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    let Some(handle) = &assets.gltf else {
        return;
    };
    let Some(gltf) = gltf_assets.get(handle) else {
        return;
    };

    let body_handles = node_mesh_handles(gltf, &nodes, &gltf_meshes, |name| {
        name == "human_export_copy"
    });
    let Some(body_handle) = body_handles.first() else {
        return;
    };
    let Some((body_positions, body_joints, body_weights)) =
        meshes.get(body_handle).and_then(skin_data)
    else {
        return;
    };

    // Only the feet and ankles are useful references.
    let references: Vec<usize> = body_positions
        .iter()
        .enumerate()
        .filter(|(_, position)| position[1] < 0.25)
        .map(|(index, _)| index)
        .collect();
    if references.is_empty() {
        return;
    }

    let shoe_handles = node_mesh_handles(gltf, &nodes, &gltf_meshes, |name| {
        name.contains("shoe")
    });
    let mut fixed_any = false;
    for handle in shoe_handles {
        let Some(mut mesh) = meshes.get_mut(&handle) else {
            continue;
        };
        if apply_body_weights(
            &mut mesh,
            &body_positions,
            &body_joints,
            &body_weights,
            &references,
        ) {
            fixed_any = true;
        }
    }

    if fixed_any {
        info!("matched shoe skin weights to the body feet");
        *done = true;
    }
}

fn node_mesh_handles(
    gltf: &Gltf,
    nodes: &Assets<GltfNode>,
    gltf_meshes: &Assets<GltfMesh>,
    matches: impl Fn(&str) -> bool,
) -> Vec<Handle<Mesh>> {
    let mut handles = Vec::new();
    for (name, node_handle) in &gltf.named_nodes {
        if !matches(&name.to_ascii_lowercase()) {
            continue;
        }
        let Some(node) = nodes.get(node_handle) else {
            continue;
        };
        let Some(mesh_handle) = &node.mesh else {
            continue;
        };
        let Some(gltf_mesh) = gltf_meshes.get(mesh_handle) else {
            continue;
        };
        for primitive in &gltf_mesh.primitives {
            handles.push(primitive.mesh.clone());
        }
    }
    handles
}

fn skin_data(mesh: &Mesh) -> Option<(Vec<[f32; 3]>, Vec<[u16; 4]>, Vec<[f32; 4]>)> {
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let Some(VertexAttributeValues::Uint16x4(joints)) =
        mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)
    else {
        return None;
    };
    let Some(VertexAttributeValues::Float32x4(weights)) =
        mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)
    else {
        return None;
    };
    Some((positions.clone(), joints.clone(), weights.clone()))
}

fn apply_body_weights(
    mesh: &mut Mesh,
    body_positions: &[[f32; 3]],
    body_joints: &[[u16; 4]],
    body_weights: &[[f32; 4]],
    references: &[usize],
) -> bool {
    let Some(VertexAttributeValues::Float32x3(shoe_positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return false;
    };
    let shoe_positions = shoe_positions.clone();

    let mut joints = Vec::with_capacity(shoe_positions.len());
    let mut weights = Vec::with_capacity(shoe_positions.len());
    for shoe in &shoe_positions {
        let mut nearest = references[0];
        let mut nearest_distance = f32::INFINITY;
        for &index in references {
            let body = body_positions[index];
            let dx = shoe[0] - body[0];
            let dy = shoe[1] - body[1];
            let dz = shoe[2] - body[2];
            let distance = dx * dx + dy * dy + dz * dz;
            if distance < nearest_distance {
                nearest_distance = distance;
                nearest = index;
            }
        }
        joints.push(body_joints[nearest]);
        weights.push(body_weights[nearest]);
    }

    mesh.insert_attribute(
        Mesh::ATTRIBUTE_JOINT_INDEX,
        VertexAttributeValues::Uint16x4(joints),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_JOINT_WEIGHT,
        VertexAttributeValues::Float32x4(weights),
    );
    true
}

/// Spawns the full character model as the player's visual (instead of a capsule).
pub fn attach_player_model(
    mut commands: Commands,
    assets: Res<PlayerModelAssets>,
    gltf_assets: Res<Assets<Gltf>>,
    players: Query<(Entity, &Character), Without<PlayerModel>>,
) {
    let Some(handle) = assets.gltf.clone() else {
        return;
    };
    let Some(gltf) = gltf_assets.get(&handle) else {
        return;
    };
    let Some(scene) = gltf.scenes.first() else {
        return;
    };
    for (entity, character) in &players {
        if character.kind != CharacterKind::Player {
            continue;
        }
        commands
            .entity(entity)
            .insert((PlayerModel, SpatialBundle::default()))
            .with_children(|parent| {
                parent.spawn((
                    SceneBundle {
                        scene: scene.clone(),
                        // Hidden until the idle animation is attached, so the
                        // T-pose rest pose is never visible on spawn.
                        visibility: Visibility::Hidden,
                        ..default()
                    },
                    PlayerModelScene,
                ));
            });
        info!("player model attached to entity {entity:?} from {PLAYER_MODEL_PATH}");
    }
}

/// Keeps the player entity on its authoritative position and facing.
pub fn sync_player_transform(
    facing: Res<PlayerFacing>,
    mut players: Query<(&Character, &Position, &mut Transform), With<PlayerModel>>,
) {
    for (character, position, mut transform) in &mut players {
        if character.kind != CharacterKind::Player {
            continue;
        }
        transform.translation = Vec3::new(position.x, PLAYER_Y_OFFSET, position.z);
        transform.rotation = Quat::from_rotation_y(facing.0);
    }
}

/// Applies the player's chosen appearance to their in-world model.
///
/// Body type + height scale the model root; skin / eye / hair / clothes / shoes
/// tint the corresponding materials; "Bald" hides the hair mesh. Idempotent, so
/// it runs every frame while the model is live. Falls back to the default
/// appearance when no creator ran (e.g. tests that enter Playing directly).
pub fn apply_player_appearance(
    creation: Option<Res<PlayerCreation>>,
    catalog: Res<CustomizationCatalog>,
    assets: Res<PlayerModelAssets>,
    gltf_assets: Res<Assets<Gltf>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut roots: Query<(Entity, &mut Transform), With<PlayerModel>>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut visibilities: Query<&mut Visibility>,
    mut logged: Local<bool>,
    mut vis_logged: Local<bool>,
    mut applied: Local<bool>,
) {
    // The in-world appearance is fixed at spawn: apply it once the model and its
    // scene are ready instead of walking the whole scene every frame.
    if *applied {
        return;
    }

    let appearance = creation
        .as_ref()
        .map(|creation| creation.0.appearance.clone())
        .unwrap_or_default();
    let scale = customization_scale(&appearance, &catalog);
    let rules = customization_mesh_rules(&appearance, &catalog);

    if !*logged {
        info!(
            "player appearance: skin={} hair={} eyes={} clothes={} shoes={} body_type={}",
            appearance.skin, appearance.hair, appearance.eyes, appearance.clothes,
            appearance.shoes, appearance.body_type
        );
        *logged = true;
    }

    let mut materials_applied = false;
    if let Some(handle) = &assets.gltf {
        if let Some(gltf) = gltf_assets.get(handle) {
            apply_customization_materials(&appearance, &catalog, gltf, &mut materials);
            materials_applied = true;
        }
    }

    let mut scene_ready = false;
    for (root, mut transform) in &mut roots {
        transform.scale = scale;
        let (shown, hidden) =
            apply_mesh_visibility(&rules, root, &children, &names, &mut visibilities);
        if shown + hidden > 0 {
            scene_ready = true;
        }
        if !*vis_logged && shown + hidden > 0 {
            info!("player mesh visibility: {shown} shown, {hidden} hidden");
            *vis_logged = true;
        }
    }

    if materials_applied && scene_ready {
        *applied = true;
    }
}

/// Attaches an `AnimationPlayer` to the glTF node the clips target.
///
/// Bevy 0.12 resolves a clip's paths by name **down from the `AnimationPlayer`'s
/// own entity**, whose `Name` must equal the clip's first path part. So we search
/// the spawned scene for the node the clip is `compatible_with` and put the player
/// there (a plain `SceneBundle` entity is unnamed, which is why it silently did
/// nothing).
pub fn attach_player_animation(
    mut commands: Commands,
    assets: Res<PlayerModelAssets>,
    gltf_assets: Res<Assets<Gltf>>,
    clips: Res<Assets<AnimationClip>>,
    scenes: Query<Entity, (With<PlayerModelScene>, Without<PlayerAnimationAttached>)>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    let Some(handle) = assets.gltf.clone() else {
        return;
    };
    let Some(gltf) = gltf_assets.get(&handle) else {
        return;
    };
    // Start on the idle clip (not an arbitrary first clip) so the model never
    // shows its T-pose rest or accidentally runs on spawn.
    let Some(clip_handle) = pick_clip(gltf, &["idle"])
        .or_else(|| gltf.named_animations.values().next().cloned())
    else {
        return;
    };
    let Some(clip) = clips.get(&clip_handle) else {
        return;
    };
    for root in &scenes {
        // The scene can spawn over several frames; only mark it attached once we
        // actually found the animated node, otherwise retry next frame.
        let mut stack = vec![root];
        let mut found = None;
        while let Some(entity) = stack.pop() {
            if let Ok(name) = names.get(entity) {
                if clip.compatible_with(name) {
                    found = Some((entity, name.as_str().to_string()));
                    break;
                }
            }
            if let Ok(kids) = children.get(entity) {
                stack.extend(kids.iter().copied());
            }
        }
        let Some((node, name)) = found else {
            continue;
        };

        // Start on the idle clip so the T-pose rest never shows.
        let mut player = AnimationPlayer::default();
        player.play(clip_handle.clone());
        player.set_repeat(RepeatAnimation::Forever);
        commands
            .entity(node)
            .insert((player, PlayerModelAnimation));
        // Reveal the model only once the idle clip is ready to play.
        commands
            .entity(root)
            .insert((PlayerAnimationAttached, Visibility::Visible));
        info!("player animation attached on scene node '{}'", name);
    }
}

/// Freezes the player's animation while the simulation is paused.
pub fn pause_player_animation(
    game_time: Res<GameTime>,
    mut players: Query<&mut AnimationPlayer, With<PlayerModelAnimation>>,
) {
    for mut player in &mut players {
        if game_time.paused {
            player.pause();
        } else {
            player.resume();
        }
    }
}
///
/// `AnimationPlayer::play` is a no-op if the requested clip is already playing,
/// so switching clips does not restart them every frame.
pub fn drive_player_animation(
    motion: Res<PlayerMotion>,
    assets: Res<PlayerModelAssets>,
    gltf_assets: Res<Assets<Gltf>>,
    mut players: Query<&mut AnimationPlayer, With<PlayerModelAnimation>>,
    mut last_state: Local<Option<(bool, bool)>>,
) {
    // Only re-pick the clip when the locomotion state changes, not every frame.
    let state = (motion.moving, motion.running);
    if last_state.as_ref() == Some(&state) {
        return;
    }

    let Some(handle) = assets.gltf.clone() else {
        return;
    };
    let Some(gltf) = gltf_assets.get(&handle) else {
        return;
    };
    let clip = if motion.running {
        pick_clip(gltf, &["run"]).or_else(|| pick_clip(gltf, &["walk"]))
    } else if motion.moving {
        pick_clip(gltf, &["walk"])
    } else {
        pick_clip(gltf, &["idle"])
    };
    let Some(clip) = clip else {
        return;
    };

    let mut played = false;
    for mut player in &mut players {
        player.play(clip.clone());
        player.set_repeat(RepeatAnimation::Forever);
        played = true;
    }
    // Only remember the state once we actually drove a player: the
    // `AnimationPlayer` is inserted via deferred commands, so the first frame
    // after attaching has no player to drive yet.
    if played {
        let clip_name = gltf
            .named_animations
            .iter()
            .find(|(_, h)| **h == clip)
            .map(|(name, _)| name.clone());
        info!("player locomotion clip -> {:?}", clip_name);
        *last_state = Some(state);
    }
}