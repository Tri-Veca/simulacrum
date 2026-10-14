//! Shared visual language for the menu screens.
//!
//! Light, clinical "Animus-like" chrome: a near-white background with a soft
//! radial vignette, a dark title, and black slanted buttons. Every menu screen
//! (home, worlds, create world, character creator) builds on these helpers so
//! they stay consistent.
//!
//! All sizes are authored in the 1920×1080 baseline design space and scaled by
//! [`crate::presentation::ui::menu::update_ui_scale`].

use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::texture::ImageSampler;
use bevy::ui::{UiImage, UiScale, ZIndex};

/// Baseline design resolution.
pub const BASE_WIDTH: f32 = 1920.0;
pub const BASE_HEIGHT: f32 = 1080.0;

/// Background `#f6f7f9`.
pub const BACKGROUND: Color = Color::rgb(0.965, 0.969, 0.976);
/// Title/heading ink `#2a2a2d`.
pub const INK: Color = Color::rgb(0.165, 0.165, 0.176);
/// Muted ink for secondary text.
pub const INK_MUTED: Color = Color::rgb(0.42, 0.42, 0.45);
/// Button label fill `#e8e8ff`.
pub const LABEL_FILL: Color = Color::rgb(0.910, 0.910, 1.0);
/// Button label outline `#6d70b0`.
pub const LABEL_OUTLINE: Color = Color::rgb(0.427, 0.439, 0.690);

/// Selected-button border brighten `#b4bac0`.
pub const SELECTED_BORDER: Color = Color::rgb(0.706, 0.729, 0.753);
/// Resting-button border `#7a7a7a` (the art's baked border is close to this).
pub const RESTING_BORDER: Color = Color::rgb(0.478, 0.478, 0.478);

/// Vignette tint and geometry.
pub const VIGNETTE_COLOR: [u8; 3] = [0xf0, 0xf1, 0xf3];
pub const VIGNETTE_RADIUS_FRACTION: f32 = 0.4;
pub const VIGNETTE_CENTER_Y_FRACTION: f32 = 0.55;
const VIGNETTE_TEXTURE_SIZE: u32 = 256;

/// The three menu art textures, loaded once.
#[derive(Resource)]
pub struct UiArt {
    pub background: Handle<Image>,
    pub logo: Handle<Image>,
    pub button: Handle<Image>,
    pub vignette: Handle<Image>,
}

/// Loads the shared menu art (background, logo, button) and builds the vignette.
pub fn load_ui_art(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.insert_resource(UiArt {
        background: asset_server.load("UI/Screens/Home/home_screen_bg.png"),
        logo: asset_server.load("UI/Screens/Home/simulacrum_logo_home_screen.png"),
        button: asset_server.load("UI/Screens/Home/home_screen_button.png"),
        vignette: images.add(vignette_image()),
    });
}

/// The two button sizes. `Small` is about 30% of `Large`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Large,
    Small,
}

impl ButtonSize {
    /// Width and height in baseline pixels.
    pub fn dims(self) -> Vec2 {
        match self {
            ButtonSize::Large => Vec2::new(340.0, 80.0),
            ButtonSize::Small => Vec2::new(102.0, 24.0),
        }
    }

    /// Label font size in baseline pixels.
    pub fn font_size(self) -> f32 {
        match self {
            ButtonSize::Large => 44.0,
            ButtonSize::Small => 15.0,
        }
    }

    /// Outline thickness; small buttons skip the outline.
    fn outline(self) -> f32 {
        match self {
            ButtonSize::Large => 2.0,
            ButtonSize::Small => 0.0,
        }
    }
}

impl UiArt {
    /// The half-width of a button, used for centering math.
    pub fn half(width: f32) -> f32 {
        width / 2.0
    }
}

/// Spawns the full screen chrome (background + centered 16:9 stage + vignette)
/// and returns the stage entity for the caller to fill with content.
///
/// `marker` is attached to the root so the screen can despawn the whole tree on
/// exit. If `title` is supplied, a heading is placed at the top of the stage.
pub fn spawn_chrome<M: Bundle>(
    commands: &mut Commands,
    art: &UiArt,
    title: Option<&str>,
    marker: M,
) -> Entity {
    let root = commands
        .spawn((
            NodeBundle {
                style: full_screen(),
                background_color: BackgroundColor(BACKGROUND),
                z_index: ZIndex::Global(100),
                ..default()
            },
            marker,
        ))
        .with_children(|root| {
            root.spawn(ImageBundle {
                style: full_screen(),
                image: UiImage::new(art.background.clone()),
                background_color: BackgroundColor(Color::WHITE),
                ..default()
            });
        })
        .id();

    let mut stage = Entity::PLACEHOLDER;
    commands.entity(root).with_children(|root| {
        stage = root
            .spawn(NodeBundle {
                style: stage_style(),
                ..default()
            })
            .with_children(|stage| {
                spawn_vignette(stage, &art.vignette);
                if let Some(title) = title {
                    heading(stage, title);
                }
            })
            .id();
    });
    stage
}

/// Style for a node that fills the whole parent.
pub fn full_screen() -> Style {
    Style {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        ..default()
    }
}

/// Style for the centered 1920×1080 baseline stage.
pub fn stage_style() -> Style {
    Style {
        position_type: PositionType::Absolute,
        width: Val::Px(BASE_WIDTH),
        height: Val::Px(BASE_HEIGHT),
        left: Val::Percent(50.0),
        top: Val::Percent(50.0),
        margin: UiRect {
            left: Val::Px(-BASE_WIDTH / 2.0),
            top: Val::Px(-BASE_HEIGHT / 2.0),
            ..default()
        },
        ..default()
    }
}

/// Adds the soft radial vignette.
pub fn spawn_vignette(stage: &mut ChildBuilder, texture: &Handle<Image>) {
    let diameter = BASE_WIDTH * VIGNETTE_RADIUS_FRACTION * 2.0;
    stage.spawn(ImageBundle {
        style: Style {
            position_type: PositionType::Absolute,
            width: Val::Px(diameter),
            height: Val::Px(diameter),
            left: Val::Percent(50.0),
            top: Val::Percent(VIGNETTE_CENTER_Y_FRACTION * 100.0),
            margin: UiRect {
                left: Val::Px(-diameter / 2.0),
                top: Val::Px(-diameter / 2.0),
                ..default()
            },
            ..default()
        },
        image: UiImage::new(texture.clone()),
        background_color: BackgroundColor(Color::WHITE),
        ..default()
    });
}

/// A dark title/heading near the top of the stage.
pub fn heading(parent: &mut ChildBuilder, text: &str) {
    parent.spawn(
        TextBundle::from_section(
            text,
            TextStyle {
                font_size: 54.0,
                color: INK,
                ..default()
            },
        )
        .with_style(Style {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Px(56.0),
            ..default()
        })
        .with_text_alignment(TextAlignment::Center),
    );
}

/// A plain text node at an absolute baseline position.
pub fn absolute_text(parent: &mut ChildBuilder, text: &str, size: f32, color: Color, left: f32, top: f32) {
    parent.spawn(
        TextBundle::from_section(
            text,
            TextStyle {
                font_size: size,
                color,
                ..default()
            },
        )
        .with_style(Style {
            position_type: PositionType::Absolute,
            left: Val::Px(left),
            top: Val::Px(top),
            ..default()
        }),
    );
}

/// Spawns a slanted black button with the given action component.
///
/// `position` supplies the placement (the caller decides absolute vs. flex); the
/// size and centering come from `size`.
pub fn button<A: Component>(
    parent: &mut ChildBuilder,
    art: &UiArt,
    label: &str,
    size: ButtonSize,
    position: Style,
    action: A,
) {
    let dims = size.dims();
    let mut style = position;
    style.width = Val::Px(dims.x);
    style.height = Val::Px(dims.y);
    style.justify_content = JustifyContent::Center;
    style.align_items = AlignItems::Center;
    // A constant 2px border (colour toggled for selection) so selecting a button
    // never shifts its contents.
    style.border = UiRect::all(Val::Px(2.0));
    parent
        .spawn((
            ButtonBundle {
                style,
                image: UiImage::new(art.button.clone()),
                background_color: BackgroundColor(Color::WHITE),
                border_color: BorderColor(Color::NONE),
                ..default()
            },
            action,
        ))
        .with_children(|button| label_text(button, label, size));
}

/// Absolute-placement style that horizontally centers a button on the stage at
/// the given baseline `top`.
pub fn absolute_center(size: ButtonSize, top: f32) -> Style {
    let dims = size.dims();
    Style {
        position_type: PositionType::Absolute,
        left: Val::Percent(50.0),
        top: Val::Px(top),
        margin: UiRect {
            left: Val::Px(-dims.x / 2.0),
            ..default()
        },
        ..default()
    }
}

/// The label inside a button. Large buttons get a 2px outline (Bevy 0.12 has no
/// native text outline, so four offset copies sit behind the fill).
fn label_text(parent: &mut ChildBuilder, text: &str, size: ButtonSize) {
    let font_size = size.font_size();
    let outline = size.outline();

    parent
        .spawn(NodeBundle {
            style: Style {
                position_type: PositionType::Relative,
                ..default()
            },
            ..default()
        })
        .with_children(|container| {
            if outline > 0.0 {
                for (dx, dy) in [
                    (-outline, 0.0),
                    (outline, 0.0),
                    (0.0, -outline),
                    (0.0, outline),
                ] {
                    container.spawn(
                        TextBundle::from_section(
                            text,
                            TextStyle {
                                font_size,
                                color: LABEL_OUTLINE,
                                ..default()
                            },
                        )
                        .with_style(Style {
                            position_type: PositionType::Absolute,
                            left: Val::Px(dx),
                            top: Val::Px(dy),
                            ..default()
                        }),
                    );
                }
            }
            container.spawn(TextBundle::from_section(
                text,
                TextStyle {
                    font_size,
                    color: LABEL_FILL,
                    ..default()
                },
            ));
        });
}

/// The background tint for a button given its interaction state.
///
/// The art fill is pure black, so a near-opaque white tint lightens it to the
/// pressed `#1a1a22` when composited over the light background.
pub fn button_background(interaction: Interaction) -> BackgroundColor {
    if interaction == Interaction::Pressed {
        BackgroundColor(Color::rgba(1.0, 1.0, 1.0, 0.9))
    } else {
        BackgroundColor(Color::WHITE)
    }
}

/// Updates `UiScale` to `min(width / 1920, height / 1080)`.
///
/// Keeps every screen proportional at 1080p/1440p/2160p and letterboxes a
/// centered 16:9 layout on non-16:9 windows.
pub fn update_ui_scale(window: Query<&Window, With<bevy::window::PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let Ok(window) = window.get_single() else {
        return;
    };
    if window.width() <= 0.0 || window.height() <= 0.0 {
        return;
    }
    let factor = (window.width() / BASE_WIDTH).min(window.height() / BASE_HEIGHT);
    if (scale.0 - factor as f64).abs() > f64::EPSILON {
        scale.0 = factor as f64;
    }
}

/// Builds the radial-gradient vignette texture in memory.
fn vignette_image() -> Image {
    let size = VIGNETTE_TEXTURE_SIZE;
    let center = (size as f32 - 1.0) / 2.0;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 - center) / center;
            let dy = (y as f32 - center) / center;
            let distance = (dx * dx + dy * dy).sqrt();
            let linear = (1.0 - distance).clamp(0.0, 1.0);
            let alpha = linear * linear * (3.0 - 2.0 * linear);
            data.extend_from_slice(&[
                VIGNETTE_COLOR[0],
                VIGNETTE_COLOR[1],
                VIGNETTE_COLOR[2],
                (alpha * 255.0) as u8,
            ]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
    );
    image.sampler = ImageSampler::linear();
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_button_is_about_thirty_percent_of_large() {
        let large = ButtonSize::Large.dims();
        let small = ButtonSize::Small.dims();
        assert!((small.x / large.x - 0.3).abs() < 0.02);
        assert!((small.y / large.y - 0.3).abs() < 0.02);
    }

    #[test]
    fn vignette_is_center_opaque_and_edge_transparent() {
        let image = vignette_image();
        let size = VIGNETTE_TEXTURE_SIZE as usize;
        let alpha_at = |x: usize, y: usize| image.data[(y * size + x) * 4 + 3];
        let centre = (size - 1) / 2;
        assert!(alpha_at(centre, centre) >= 250);
        assert_eq!(alpha_at(0, 0), 0);
    }
}
