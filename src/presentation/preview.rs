//! Live 3D character preview for the creator.
//!
//! Renders the shared humanoid base mesh
//! (`assets/characters/Casual_Male.glb`, CC0) into a rectangular viewport on top
//! of the creator UI, so the player sees their character respond to appearance
//! choices. Skin / clothes / hair are recoloured by editing the glTF's named
//! materials; body type and height scale the model; an Idle clip plays.
//!
//! It is built to be swapped for a morph-capable mesh: [`sync_preview_model`]
//! marks the seam where `Appearance.morphs` becomes `MorphWeights`.
//!
//! The studio sits far from the town and on render layer 1 with its own lights,
//! so it is fully isolated from the town scene on layer 0.

use bevy::animation::RepeatAnimation;
use bevy::core_pipeline::clear_color::ClearColorConfig;
use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::render::camera::Viewport;
use bevy::render::primitives::Aabb;
use bevy::render::render_resource::Face;
use bevy::render::view::RenderLayers;
use bevy::window::PrimaryWindow;

use crate::presentation::ui::creator::CreatorState;
use crate::presentation::ui::design::{BASE_HEIGHT, BASE_WIDTH};

/// The model shown in the character-creator preview (the non-T-pose, natural
/// A-pose export, so the character stands with arms relaxed).
pub const PREVIEW_MODEL_PATH: &str = "characters/basic_human_2.glb";

/// Render layer reserved for the preview (the town is layer 0).
pub const PREVIEW_LAYER: u8 = 1;

/// The preview rectangle in baseline (1920×1080) design coordinates.
pub const PREVIEW_X: f32 = 140.0;
pub const PREVIEW_Y: f32 = 168.0;
pub const PREVIEW_W: f32 = 420.0;
pub const PREVIEW_H: f32 = 840.0;

/// Where the studio is parked, far from the town.
const STUDIO_ORIGIN: Vec3 = Vec3::new(0.0, 0.0, -1000.0);
/// Camera distance and look height.
const CAMERA_DISTANCE: f32 = 3.6;
const LOOK_HEIGHT: f32 = 0.95;

/// Marker for the preview camera.
#[derive(Component)]
pub struct PreviewCamera;

/// Marker for the model's root, which carries the overall scale.
#[derive(Component)]
pub struct PreviewModelRoot;

/// Marker for every preview entity, so the rig can be despawned on exit.
#[derive(Component)]
pub struct PreviewEntity;

/// Marks a scene descendant that already has the preview render layer.
#[derive(Component)]
pub struct PreviewLayerTagged;

/// Marks a preview camera that has already been framed on the model.
#[derive(Component)]
pub struct PreviewFramed;

/// The loaded base mesh and whether its scene has been spawned.
#[derive(Resource)]
pub struct PreviewModel {
    gltf: Handle<Gltf>,
    attached: bool,
}

/// Loads the base mesh and spawns the preview camera, lights, and root.
pub fn setup_preview(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn((
        Camera3dBundle {
            camera: Camera {
                // Above the main camera, so the studio draws over the UI.
                order: 1,
                ..default()
            },
            camera_3d: Camera3d {
                // Do NOT clear: a custom clear colour wipes the whole render
                // target (ignoring this camera's viewport), which would erase the
                // creator UI every frame. The UI's light background shows through
                // behind the model instead.
                clear_color: ClearColorConfig::None,
                ..default()
            },
            projection: PerspectiveProjection {
                fov: 45.0_f32.to_radians(),
                ..default()
            }
            .into(),
            transform: Transform::from_translation(
                STUDIO_ORIGIN + Vec3::new(0.0, LOOK_HEIGHT, CAMERA_DISTANCE),
            )
            .looking_at(STUDIO_ORIGIN + Vec3::new(0.0, LOOK_HEIGHT, 0.0), Vec3::Y),
            ..default()
        },
        PreviewCamera,
        PreviewEntity,
        // The preview camera must not also draw the UI into its viewport.
        UiCameraConfig { show_ui: false },
        RenderLayers::layer(PREVIEW_LAYER),
    ));

    // Key + fill lights, isolated to the preview layer.
    for (offset, illuminance) in [
        (Vec3::new(2.0, 4.0, 3.0), 9000.0),
        (Vec3::new(-3.0, 2.0, 2.0), 4000.0),
    ] {
        commands.spawn((
            DirectionalLightBundle {
                directional_light: DirectionalLight {
                    illuminance,
                    // A studio preview needs clean form shading, not shadow acne.
                    shadows_enabled: false,
                    ..default()
                },
                transform: Transform::from_translation(STUDIO_ORIGIN + offset)
                    .looking_at(STUDIO_ORIGIN + Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
                ..default()
            },
            PreviewEntity,
            RenderLayers::layer(PREVIEW_LAYER),
        ));
    }

    commands.spawn((
        SpatialBundle {
            transform: Transform::from_translation(STUDIO_ORIGIN),
            ..default()
        },
        PreviewModelRoot,
        PreviewEntity,
        RenderLayers::layer(PREVIEW_LAYER),
    ));

    commands.insert_resource(PreviewModel {
        gltf: asset_server.load(PREVIEW_MODEL_PATH),
        attached: false,
    });
}

/// Spawns the base-mesh scene under the preview root once the glTF has loaded.
pub fn attach_preview_model(
    mut commands: Commands,
    mut model: ResMut<PreviewModel>,
    gltf_assets: Res<Assets<Gltf>>,
    roots: Query<Entity, With<PreviewModelRoot>>,
) {
    if model.attached {
        return;
    }
    let Some(gltf) = gltf_assets.get(&model.gltf) else {
        return;
    };
    let Some(scene) = gltf.scenes.first() else {
        return;
    };
    let Ok(root) = roots.get_single() else {
        return;
    };

    // Play an idle clip on the scene root.
    let mut player = AnimationPlayer::default();
    let clip = pick_clip(gltf, &["idle"])
        .or_else(|| gltf.named_animations.values().next().cloned());
    if let Some(clip) = clip {
        player.play(clip);
        player.set_repeat(RepeatAnimation::Forever);
    }

    commands.entity(root).with_children(|parent| {
        parent.spawn((
            SceneBundle {
                scene: scene.clone(),
                ..default()
            },
            player,
            PreviewEntity,
        ));
    });
    model.attached = true;
}

/// Puts every scene descendant on the preview render layer, and hides exporter
/// duplicates.
///
/// glTF scene entities spawn on layer 0; without this they would appear in the
/// town and would not be lit by the preview lights. Some MakeHuman exports leave
/// a second copy of the character (`<name>_export_copy`); when a node has both an
/// original and its `_export_copy` sibling, only the copy is hidden — a lone
/// `*_export_copy` (like this project's current base) is left visible.
pub fn tag_preview_render_layers(
    mut commands: Commands,
    roots: Query<Entity, With<PreviewModelRoot>>,
    children: Query<&Children>,
    names: Query<&Name>,
    tagged: Query<(), With<PreviewLayerTagged>>,
) {
    let layer = RenderLayers::layer(PREVIEW_LAYER);
    let trim = |name: &str| name.trim_end_matches(|c: char| c == '.' || c == ' ').to_string();
    for root in &roots {
        let mut stack = vec![root];
        while let Some(entity) = stack.pop() {
            if tagged.get(entity).is_err() {
                commands.entity(entity).insert((layer.clone(), PreviewLayerTagged));
            }
            let Ok(kids) = children.get(entity) else {
                continue;
            };
            let named: Vec<(Entity, String)> = kids
                .iter()
                .map(|child| {
                    (
                        *child,
                        names
                            .get(*child)
                            .map(|name| name.as_str().to_string())
                            .unwrap_or_default(),
                    )
                })
                .collect();
            for (child, name) in &named {
                if let Some(base) = name.strip_suffix("_export_copy") {
                    let base = trim(base);
                    let has_original = named
                        .iter()
                        .any(|(other, other_name)| other != child && trim(other_name) == base);
                    if has_original {
                        commands.entity(*child).insert(Visibility::Hidden);
                        continue;
                    }
                }
                stack.push(*child);
            }
        }
    }
}

/// Keeps the preview camera's viewport aligned with the UI's preview rectangle.
pub fn update_preview_viewport(
    window: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<&mut Camera, With<PreviewCamera>>,
) {
    let Ok(window) = window.get_single() else {
        return;
    };
    let width = window.width();
    let height = window.height();
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let scale = (width / BASE_WIDTH).min(height / BASE_HEIGHT);
    let scale_factor = window.scale_factor() as f32;
    let stage_w = BASE_WIDTH * scale;
    let stage_h = BASE_HEIGHT * scale;
    let origin_x = (width - stage_w) / 2.0;
    let origin_y = (height - stage_h) / 2.0;

    let x = (origin_x + PREVIEW_X * scale) * scale_factor;
    let y = (origin_y + PREVIEW_Y * scale) * scale_factor;
    let w = PREVIEW_W * scale * scale_factor;
    let h = PREVIEW_H * scale * scale_factor;

    for mut camera in &mut cameras {
        camera.viewport = Some(Viewport {
            physical_position: UVec2::new(x.max(0.0) as u32, y.max(0.0) as u32),
            physical_size: UVec2::new(w.max(1.0) as u32, h.max(1.0) as u32),
            depth: 0.0..1.0,
        });
    }
}

/// Fraction of the preview viewport's height the model should fill.
const PREVIEW_FILL: f32 = 0.75;

/// Frames the preview camera on the model (once per camera spawn) and logs
/// diagnostics.
///
/// The model size comes from the union of its meshes' `Aabb`s, so framing is
/// independent of resolution and of the model's own scale: the model is centered
/// and fills [`PREVIEW_FILL`] of the preview viewport's height. Framing happens
/// once, so changing body size in the creator is visible rather than
/// auto-compensated.
#[allow(clippy::too_many_arguments)]
pub fn frame_preview_camera(
    mut commands: Commands,
    root: Query<Entity, With<PreviewModelRoot>>,
    children: Query<&Children>,
    aabbs: Query<(&Aabb, &GlobalTransform)>,
    material_handles: Query<&Handle<StandardMaterial>>,
    materials: Res<Assets<StandardMaterial>>,
    lights: Query<&DirectionalLight, With<PreviewEntity>>,
    mut cameras: Query<
        (Entity, &mut Transform, &Projection),
        (With<PreviewCamera>, Without<PreviewFramed>),
    >,
) {
    let Ok(root) = root.get_single() else {
        return;
    };

    // Union the world-space AABBs of every mesh under the model root.
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    let mut found = false;
    let mut handles: Vec<Handle<StandardMaterial>> = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Ok((aabb, global)) = aabbs.get(entity) {
            let (scale, _, translation) = global.to_scale_rotation_translation();
            let center = translation + Vec3::from(aabb.center);
            let half = scale * Vec3::from(aabb.half_extents);
            min = min.min(center - half);
            max = max.max(center + half);
            found = true;
        }
        if let Ok(handle) = material_handles.get(entity) {
            handles.push(handle.clone());
        }
        if let Ok(children) = children.get(entity) {
            stack.extend(children.iter().copied());
        }
    }
    if !found {
        return;
    }

    let center = (min + max) * 0.5;
    let height = (max.y - min.y).max(0.1);
    let mut seen = std::collections::HashSet::new();

    for (entity, mut transform, projection) in &mut cameras {
        let vfov = match projection {
            Projection::Perspective(perspective) => perspective.fov,
            _ => 45.0_f32.to_radians(),
        };
        let distance = (height * 0.5 / PREVIEW_FILL) / (vfov * 0.5).tan();
        transform.translation = Vec3::new(center.x, center.y, center.z + distance);
        transform.look_at(center, Vec3::Y);
        commands.entity(entity).insert(PreviewFramed);

        info!(
            "preview AABB min=({:.3},{:.3},{:.3}) max=({:.3},{:.3},{:.3}) size=({:.3},{:.3},{:.3})",
            min.x, min.y, min.z, max.x, max.y, max.z,
            max.x - min.x, max.y - min.y, max.z - min.z
        );
        if let Projection::Perspective(perspective) = projection {
            info!(
                "preview camera pos=({:.2},{:.2},{:.2}) fov={:.1}deg near={} far={}",
                transform.translation.x, transform.translation.y, transform.translation.z,
                perspective.fov.to_degrees(), perspective.near, perspective.far
            );
        }
        for light in &lights {
            info!(
                "preview light illuminance={} shadows_enabled={}",
                light.illuminance, light.shadows_enabled
            );
        }
        for handle in &handles {
            if !seen.insert(handle.id()) {
                continue;
            }
            if let Some(material) = materials.get(handle) {
                info!(
                    "preview material alpha={:?} cull={:?} has_base_colour_texture={} base_colour={:?}",
                    material.alpha_mode,
                    material.cull_mode,
                    material.base_color_texture.is_some(),
                    material.base_color
                );
            }
        }
    }
}

/// Despawns the preview camera, lights, and model.
pub fn despawn_preview(mut commands: Commands, entities: Query<Entity, With<PreviewEntity>>) {
    for entity in &entities {
        commands.entity(entity).despawn_recursive();
    }
    commands.remove_resource::<PreviewModel>();
}

/// Applies the current appearance to the model: scale, then material colours.
///
/// The base mesh has named materials (`Skin`, `Shirt`, `Pants`, `Belt`, `Face`,
/// `Hair`), so appearance recolours them directly. When a morph-capable mesh is
/// added, also set `MorphWeights` from `appearance.morphs` at the marked TODO.
pub fn sync_preview_model(
    state: Res<CreatorState>,
    model: Res<PreviewModel>,
    gltf_assets: Res<Assets<Gltf>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut roots: Query<&mut Transform, With<PreviewModelRoot>>,
) {
    let appearance = &state.config.appearance;

    for mut transform in &mut roots {
        let scale = body_type_scale(&appearance.body_type);
        transform.scale = Vec3::new(scale.x, scale.y * appearance.height, scale.z);
    }

    let Some(gltf) = gltf_assets.get(&model.gltf) else {
        return;
    };

    let skin = skin_color(&appearance.skin);
    let shirt = clothes_color(&appearance.clothes);
    let hair = hair_color(&appearance.hair);

    set_material(&mut materials, gltf, "Skin", skin);
    set_material(&mut materials, gltf, "Shirt", shirt);
    set_material(&mut materials, gltf, "Pants", darken(shirt, 0.6));
    set_material(&mut materials, gltf, "Hair", hair);

    // MakeHuman/Blender exports everything as `alphaMode=BLEND` + `doubleSided`.
    configure_human_materials(&mut materials, gltf);
    // TODO(human-model): with a morph-capable mesh, set `MorphWeights` from
    // `appearance.morphs` here instead of only recolouring materials.
    // `Eyes` and `Features` currently have no dedicated material/mesh, so they
    // are stored on the config but not yet visible on this base mesh.
}

/// Finds a named animation clip whose name contains any keyword (case-insensitive).
///
/// Prefers names that *start with* the keyword, and always skips crouch/jump/land
/// variants so a `Crouch_Idle_RT` never wins over `Idle_A_RT`.
pub fn pick_clip(gltf: &Gltf, keywords: &[&str]) -> Option<Handle<AnimationClip>> {
    let mut entries: Vec<(&String, &Handle<AnimationClip>)> = gltf.named_animations.iter().collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    let bad = |name: &str| ["crouch", "jump", "land"].iter().any(|b| name.contains(b));

    for keyword in keywords {
        let keyword = keyword.to_ascii_lowercase();
        for (name, handle) in &entries {
            let lower = name.to_ascii_lowercase();
            if bad(&lower) {
                continue;
            }
            if lower.starts_with(&keyword) {
                return Some((*handle).clone());
            }
        }
        for (name, handle) in &entries {
            let lower = name.to_ascii_lowercase();
            if bad(&lower) {
                continue;
            }
            if lower.contains(&keyword) {
                return Some((*handle).clone());
            }
        }
    }
    None
}

/// Normalises MakeHuman/Blender materials for rendering.
///
/// The exporter writes every material as `alphaMode=BLEND` + `doubleSided`,
/// which sorts badly. Solids become opaque with back-face culling; hair-like
/// cut-outs get an alpha mask. Shared by the creator preview and the in-world
/// player model.
pub fn configure_human_materials(materials: &mut Assets<StandardMaterial>, gltf: &Gltf) {
    for (name, handle) in &gltf.named_materials {
        let Some(material) = materials.get_mut(handle) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        let is_cutout = [
            "hair", "afro", "lash", "brow", "beard", "moustache", "facial",
            "short", "long", "ponytail", "bob", "braid", "buzz", "crop",
        ]
        .iter()
        .any(|keyword| lower.contains(keyword));
        if is_cutout {
            material.alpha_mode = AlphaMode::Mask(0.5);
            material.cull_mode = None;
        } else {
            material.alpha_mode = AlphaMode::Opaque;
            material.cull_mode = Some(Face::Back);
        }
    }
}

fn set_material(
    materials: &mut Assets<StandardMaterial>,
    gltf: &Gltf,
    name: &str,
    color: Color,
) {
    if let Some(handle) = gltf.named_materials.get(name) {
        if let Some(material) = materials.get_mut(handle) {
            material.base_color = color;
        }
    }
}

/// Multiplies a colour's RGB toward black (for pants shading).
fn darken(color: Color, factor: f32) -> Color {
    let linear = color.as_linear_rgba_f32();
    Color::rgba(
        linear[0] * factor,
        linear[1] * factor,
        linear[2] * factor,
        linear[3],
    )
}

// ---- Appearance → colour mapping -------------------------------------------

fn body_type_scale(label: &str) -> Vec3 {
    match label {
        "Slim" => Vec3::new(0.92, 1.0, 0.92),
        "Athletic" => Vec3::new(1.08, 1.03, 1.08),
        "Heavy" => Vec3::new(1.2, 0.98, 1.2),
        "Tall" => Vec3::new(0.98, 1.15, 0.98),
        "Petite" => Vec3::new(0.9, 0.85, 0.9),
        _ => Vec3::ONE,
    }
}

fn skin_color(label: &str) -> Color {
    match label {
        "Fair" => Color::rgb(0.98, 0.86, 0.78),
        "Light" => Color::rgb(0.92, 0.78, 0.68),
        "Olive" => Color::rgb(0.80, 0.66, 0.50),
        "Tan" => Color::rgb(0.74, 0.56, 0.40),
        "Brown" => Color::rgb(0.56, 0.39, 0.28),
        "Deep" => Color::rgb(0.35, 0.24, 0.18),
        _ => Color::rgb(0.85, 0.68, 0.56), // Medium
    }
}

fn hair_color(label: &str) -> Color {
    match label {
        "Buzz" => Color::rgb(0.12, 0.10, 0.09),
        "Crop" => Color::rgb(0.20, 0.16, 0.12),
        "Bob" => Color::rgb(0.42, 0.24, 0.12),
        "Long" => Color::rgb(0.78, 0.66, 0.38),
        "Ponytail" => Color::rgb(0.35, 0.22, 0.14),
        "Bald" => Color::rgb(0.0, 0.0, 0.0),
        _ => Color::rgb(0.30, 0.22, 0.16), // Short
    }
}

fn clothes_color(label: &str) -> Color {
    match label {
        "Formal" => Color::rgb(0.12, 0.13, 0.18),
        "Athletic" => Color::rgb(0.16, 0.38, 0.62),
        "Work" => Color::rgb(0.32, 0.34, 0.30),
        "Punk" => Color::rgb(0.22, 0.10, 0.14),
        "Preppy" => Color::rgb(0.55, 0.42, 0.24),
        _ => Color::rgb(0.30, 0.32, 0.38), // Casual
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_appearance_option_maps_to_a_colour() {
        // Smoke: the palettes handle each option without panicking.
        for label in ["Fair", "Light", "Medium", "Olive", "Tan", "Brown", "Deep"] {
            let _ = skin_color(label);
        }
        for label in ["Casual", "Formal", "Athletic", "Work", "Punk", "Preppy"] {
            let _ = clothes_color(label);
        }
    }

    #[test]
    fn darken_reduces_rgb() {
        let dark = darken(Color::rgb(1.0, 1.0, 1.0), 0.5);
        let linear = dark.as_linear_rgba_f32();
        assert!(linear[0] < 1.0);
        assert_eq!(linear[3], 1.0);
    }
}
