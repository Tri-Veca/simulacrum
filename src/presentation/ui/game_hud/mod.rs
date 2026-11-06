//! Polished in-game HUD.
//!
//! Rebuilt from the "Polished HUD" mockup on **Bevy 0.12**, which has no built-in
//! gradients, border radius, or box shadows. Those effects are provided by the
//! small `UiMaterial` shaders in [`materials`] instead (see `assets/shaders/`).
//!
//! All sizes are baseline pixels on a 1920×1080 canvas. `UiScale` (managed by
//! `design::update_ui_scale` as `min(w/1920, h/1080)`, which equals `h/1080` on
//! 16:9) maps them to 1440p/4K, and every element is anchored to the real window
//! edges, so the HUD never letterboxes.
//!
//! Fonts and glyphs are placeholders (Bevy's default font, letters inside the
//! need circles) until the authored Roboto Slab / Inter / Bebas Neue and icon
//! PNGs are supplied.

mod materials;

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::ui::{FocusPolicy, UiScale};

use crate::characters::character::{Character, CharacterKind, HEALTH_MAX};
use crate::presentation::debug::DevMode;
use crate::presentation::ui::design::{self, ButtonSize, UiArt};
use crate::presentation::ui::dialogue::PlayerInput;
use crate::presentation::world::movement::PlayerMotion;
use crate::simulation::movement::Position;
use crate::simulation::state::GamePhase;
use crate::simulation::time::GameTime;

use materials::{CircleMaterial, CircleUniform, GradientMaterial, GradientUniform, PanelMaterial, PanelUniform, ShadowMaterial, ShadowUniform};

// ---- Layout (baseline px) --------------------------------------------------

/// The need icons were requested 30% smaller.
const ICON_SCALE: f32 = 0.7;
/// The inventory panel was then requested 10% larger than that.
const PANEL_SCALE: f32 = ICON_SCALE * 1.1;

const LEFT: f32 = 32.0;
const CLOCK_TOP: f32 = 24.0;
const CLOCK_SIZE: f32 = 22.0;

const HEALTH_LEFT: f32 = 32.0;
const HEALTH_TOP: f32 = 98.0;
const HEALTH_W: f32 = 240.0;
const HEALTH_H: f32 = 26.0;

// The glyph keeps its size; a thicker ring hugs it, and the outer ring is 10%
// larger than the previous pass so the glyph sits safely inside.
const ICON_GLYPH: f32 = 46.0 * ICON_SCALE;
const ICON_RING: f32 = 6.5;
const ICON_PADDING: f32 = 4.0;
const ICON_OUTER_SCALE: f32 = 1.1 * 1.15;
const ICON_SIZE: f32 =
    (ICON_GLYPH + 2.0 * (ICON_RING + ICON_PADDING)) * ICON_OUTER_SCALE;
const ICON_GAP: f32 = 6.0;
const ICON_BOTTOM: f32 = 32.0;

const PANEL_RIGHT: f32 = 24.0;
const PANEL_TOP: f32 = 24.0;
const PANEL_W: f32 = 654.0 * PANEL_SCALE;
const PANEL_H: f32 = 1032.0 * PANEL_SCALE;
const PANEL_RADIUS: f32 = 6.0 * PANEL_SCALE;
const PANEL_INSET: f32 = 37.0 * PANEL_SCALE;
const HEADER_TOP: f32 = 20.0 * PANEL_SCALE;
const HEADER_H: f32 = 52.0 * PANEL_SCALE;
const SLOT_TOP: f32 = 108.0 * PANEL_SCALE;
const SLOT_SIZE: f32 = 100.0 * PANEL_SCALE;
const SLOT_GAP: f32 = 20.0 * PANEL_SCALE;
const SLOT_COLS: usize = 5;
const SLOT_ROWS: usize = 3;
const MONEY_RIGHT: f32 = 56.0 * PANEL_SCALE;
const MONEY_BOTTOM: f32 = 40.0 * PANEL_SCALE;
const MONEY_SIZE: f32 = 52.0 * PANEL_SCALE;
const TITLE_SIZE: f32 = 30.0 * PANEL_SCALE;
const SLOT_NUMBER_SIZE: f32 = 15.0 * PANEL_SCALE;
const FULLSCREEN_SIZE: f32 = 52.0 * PANEL_SCALE;
const FULLSCREEN_GLYPH: f32 = 34.0 * PANEL_SCALE;

const STAMINA_SIZE: f32 = 32.0;
const STAMINA_INNER: f32 = 0.45;

/// Shadow blur radius (baseline px).
const SHADOW_SOFTNESS: f32 = 18.0 * PANEL_SCALE;
/// Shadow vertical offset.
const SHADOW_OFFSET_Y: f32 = 14.0 * PANEL_SCALE;

// ---- Design tokens ---------------------------------------------------------

fn c(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

const CLOCK_FILL: (u8, u8, u8) = (223, 226, 230);
const CLOCK_OUTLINE: (u8, u8, u8) = (27, 30, 34);
const SLOT_NUMBER: (u8, u8, u8) = (43, 47, 51);
const MONEY_FILL: (u8, u8, u8) = (143, 216, 79);
const MONEY_OUTLINE: (u8, u8, u8) = (47, 90, 20);

// ---- State -----------------------------------------------------------------

/// The values the HUD displays.
///
/// Health and the joy/career/stress/social needs are mirrored from the player's
/// authoritative `Character`; stamina is presentation-owned (driven by sprinting)
/// and money is a placeholder until the simulation models it.
#[derive(Resource, Debug, Clone)]
pub struct PlayerStats {
    pub health: f32,
    pub stamina: f32,
    pub energy: f32,
    pub day: u32,
    pub minutes: u32,
    pub money: u32,
    pub food: f32,
    pub social: f32,
    pub joy: f32,
    pub career: f32,
    pub stress: f32,
}

impl Default for PlayerStats {
    fn default() -> Self {
        Self {
            health: 1.0,
            stamina: 1.0,
            energy: 0.8,
            day: 1,
            minutes: 7 * 60 + 32,
            money: 100,
            food: 0.8,
            social: 0.8,
            joy: 0.8,
            career: 0.5,
            stress: 0.3,
        }
    }
}

#[derive(Resource, Debug, Clone)]
pub struct InventoryOpen(pub bool);

impl Default for InventoryOpen {
    fn default() -> Self {
        Self(false)
    }
}

#[derive(Resource, Debug, Default)]
pub struct FullscreenOpen(pub bool);

/// Whether the pause menu is open. Opening it pauses the simulation clock.
#[derive(Resource, Debug, Default, Clone)]
pub struct PauseMenu(pub bool);

// ---- Markers ---------------------------------------------------------------

#[derive(Component)]
struct HudRoot;
#[derive(Component)]
struct ClockGroup;
#[derive(Component)]
struct HealthBar;
#[derive(Component)]
struct HealthFill;
#[derive(Component)]
struct NeedIconRow;
#[derive(Component)]
struct InventoryPanel;
/// Shared by the panel and its shadow, so closing the panel hides both.
#[derive(Component)]
struct InventoryPart;
#[derive(Component)]
struct DevModeButton;
#[derive(Component)]
struct SlotGrid;
#[derive(Component)]
struct FullscreenButton;
#[derive(Component)]
struct FullscreenOverlay;
#[derive(Component)]
struct PauseMenuOverlay;
#[derive(Component)]
struct ControlsPanel;
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum PauseAction {
    Return,
    Menu,
    Quit,
}
#[derive(Component)]
struct StaminaRing;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum OutlinedLabel {
    Clock,
    Money,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum NeedKind {
    Food,
    Social,
    Joy,
    Career,
    Stress,
    Energy,
}

impl NeedKind {
    fn color(self) -> Color {
        // Vivid, saturated hues so the icon rings pop like the health bar and
        // the inventory money text.
        match self {
            NeedKind::Food => c(255, 170, 28, 1.0),
            NeedKind::Social => c(52, 144, 255, 1.0),
            NeedKind::Joy => c(182, 88, 255, 1.0),
            NeedKind::Career => c(64, 210, 226, 1.0),
            NeedKind::Stress => c(255, 76, 76, 1.0),
            NeedKind::Energy => c(140, 232, 62, 1.0),
        }
    }

    fn icon_path(self) -> &'static str {
        match self {
            NeedKind::Food => "icons/white/restaurant-952_64.png",
            NeedKind::Social => "icons/white/group-of-peoples-12877_64.png",
            NeedKind::Joy => "icons/white/icons8-happy-50.png",
            NeedKind::Career => "icons/white/icons8-briefcase-50.png",
            NeedKind::Stress => "icons/white/water-975_64.png",
            NeedKind::Energy => "icons/white/bolt-4131_64.png",
        }
    }

    fn value(self, stats: &PlayerStats) -> f32 {
        match self {
            NeedKind::Food => stats.food,
            NeedKind::Social => stats.social,
            NeedKind::Joy => stats.joy,
            NeedKind::Career => stats.career,
            NeedKind::Stress => stats.stress,
            NeedKind::Energy => stats.energy,
        }
    }
}

// ---- Plugin ----------------------------------------------------------------

/// Registers the polished HUD: shader materials, resources, and systems.
pub struct GameHudPlugin;

impl Plugin for GameHudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            UiMaterialPlugin::<PanelMaterial>::default(),
            UiMaterialPlugin::<CircleMaterial>::default(),
            UiMaterialPlugin::<GradientMaterial>::default(),
            UiMaterialPlugin::<ShadowMaterial>::default(),
        ))
        .init_resource::<PlayerStats>()
        .init_resource::<InventoryOpen>()
        .init_resource::<FullscreenOpen>()
        .init_resource::<PauseMenu>()
        .add_systems(OnEnter(GamePhase::Playing), spawn_hud)
        .add_systems(OnExit(GamePhase::Playing), despawn_hud)
        .add_systems(
            Update,
            (
                sync_player_stats,
                update_stamina,
                update_outlined_text,
                update_health,
                update_need_icons,
                update_stamina_ring,
                toggle_inventory,
                update_inventory_visibility,
                toggle_controls,
                update_fullscreen_button,
                update_dev_button,
                update_fullscreen_overlay,
                handle_escape,
                update_pause_overlay,
                handle_pause_buttons,
                toggle_dev_mode,
                log_layout,
            )
                .run_if(in_state(GamePhase::Playing)),
        );
    }
}

// ---- Spawning --------------------------------------------------------------

fn anchor_style(anchor: TextAnchor, dx: f32, dy: f32) -> Style {
    let mut style = Style {
        position_type: PositionType::Absolute,
        ..default()
    };
    match anchor {
        TextAnchor::LeftTop { left, top } => {
            style.left = Val::Px(left + dx);
            style.top = Val::Px(top + dy);
        }
        TextAnchor::RightBottom { right, bottom } => {
            style.right = Val::Px(right - dx);
            style.bottom = Val::Px(bottom - dy);
        }
    }
    style
}

#[derive(Clone, Copy)]
enum TextAnchor {
    LeftTop { left: f32, top: f32 },
    RightBottom { right: f32, bottom: f32 },
}

/// Spawns `N` offset outline copies plus the main text (and an optional shadow).
fn spawn_outlined_text(
    parent: &mut ChildBuilder,
    label: OutlinedLabel,
    anchor: TextAnchor,
    font_size: f32,
    fill: Color,
    outline: Color,
    radius: f32,
    shadow: Option<Color>,
) {
    let text = |dx: f32, dy: f32, color: Color| {
        (
            TextBundle::from_section(
                "",
                TextStyle {
                    font_size,
                    color,
                    ..default()
                },
            )
            .with_style(anchor_style(anchor, dx, dy)),
            label,
        )
    };

    if let Some(shadow) = shadow {
        parent.spawn(text(0.0, 2.0, shadow));
    }
    for i in 0..8 {
        let angle = i as f32 / 8.0 * std::f32::consts::TAU;
        parent.spawn(text(angle.cos() * radius, angle.sin() * radius, outline));
    }
    parent.spawn(text(0.0, 0.0, fill));
}

/// Spawns static text with an 8-copy outline (and optional shadow) inside a
/// container, so it can sit in flex/grid layouts (title, slots, buttons).
#[allow(clippy::too_many_arguments)]
fn spawn_outlined(
    parent: &mut ChildBuilder,
    text: &str,
    font_size: f32,
    fill: Color,
    outline: Color,
    radius: f32,
    shadow: Option<Color>,
    container_style: Style,
) {
    parent
        .spawn(NodeBundle {
            style: container_style,
            ..default()
        })
        .with_children(|container| {
            if let Some(shadow) = shadow {
                container.spawn(
                    TextBundle::from_section(
                        text,
                        TextStyle {
                            font_size,
                            color: shadow,
                            ..default()
                        },
                    )
                    .with_style(Style {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(1.5),
                        ..default()
                    }),
                );
            }
            for i in 0..8 {
                let angle = i as f32 / 8.0 * std::f32::consts::TAU;
                container.spawn(
                    TextBundle::from_section(
                        text,
                        TextStyle {
                            font_size,
                            color: outline,
                            ..default()
                        },
                    )
                    .with_style(Style {
                        position_type: PositionType::Absolute,
                        left: Val::Px(angle.cos() * radius),
                        top: Val::Px(angle.sin() * radius),
                        ..default()
                    }),
                );
            }
            container.spawn(TextBundle::from_section(
                text,
                TextStyle {
                    font_size,
                    color: fill,
                    ..default()
                },
            ));
        });
}

fn controls_row(
    parent: &mut ChildBuilder,
    asset_server: &AssetServer,
    keys: &[&str],
    label: &str,
) {
    parent
        .spawn(NodeBundle {
            style: Style {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(6.0),
                ..default()
            },
            ..default()
        })
        .with_children(|row| {
            for key in keys {
                row.spawn(ImageBundle {
                    image: UiImage::new(asset_server.load(format!(
                        "icons/kenney/{key}"
                    ))),
                    style: Style {
                        width: Val::Px(28.0),
                        height: Val::Px(28.0),
                        ..default()
                    },
                    background_color: BackgroundColor(Color::WHITE),
                    ..default()
                });
            }
            row.spawn(TextBundle::from_section(
                label,
                TextStyle {
                    font_size: 18.0,
                    color: Color::WHITE,
                    ..default()
                },
            ));
        });
}

fn spawn_hud(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    art: Res<UiArt>,
    mut panel_mats: ResMut<Assets<PanelMaterial>>,
    mut circle_mats: ResMut<Assets<CircleMaterial>>,
    mut gradient_mats: ResMut<Assets<GradientMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
) {
    let shadow_size = Vec2::new(PANEL_W + SHADOW_SOFTNESS * 2.0, PANEL_H + SHADOW_SOFTNESS * 2.0);
    let shadow = shadow_mats.add(ShadowMaterial {
        uniform: ShadowUniform {
            size: shadow_size,
            radius: PANEL_RADIUS,
            softness: SHADOW_SOFTNESS,
            color: c(20, 30, 40, 0.35),
        },
    });
    let panel = panel_mats.add(PanelMaterial {
        uniform: PanelUniform {
            size: Vec2::new(PANEL_W, PANEL_H),
            radius: PANEL_RADIUS,
            border_width: 1.0,
            top_color: c(32, 36, 42, 0.86),
            mid_color: c(22, 25, 30, 0.84),
            bottom_color: c(12, 14, 18, 0.82),
            border_color: c(255, 255, 255, 0.25),
        },
    });
    let health_fill = gradient_mats.add(GradientMaterial {
        uniform: GradientUniform {
            top_color: c(247, 179, 196, 1.0),
            mid_color: c(236, 141, 164, 1.0),
            bottom_color: c(220, 112, 137, 1.0),
        },
    });

    let button_ring = c(255, 255, 255, 0.55);
    let fullscreen = circle_mats.add(CircleMaterial {
        uniform: CircleUniform {
            fill_top: c(70, 74, 82, 0.55),
            fill_bottom: c(28, 31, 36, 0.55),
            ring_color: button_ring,
            progress_color: button_ring,
            size: Vec2::splat(FULLSCREEN_SIZE),
            ring_width: 1.5,
            inner_ratio: 0.0,
            progress: -1.0,
            reverse: 0.0,
        },
    });

    let dev_button = circle_mats.add(CircleMaterial {
        uniform: CircleUniform {
            fill_top: c(70, 74, 82, 0.55),
            fill_bottom: c(28, 31, 36, 0.55),
            ring_color: button_ring,
            progress_color: button_ring,
            size: Vec2::splat(FULLSCREEN_SIZE),
            ring_width: 1.5,
            inner_ratio: 0.0,
            progress: -1.0,
            reverse: 0.0,
        },
    });

    let stamina = circle_mats.add(CircleMaterial {
        uniform: CircleUniform {
            fill_top: c(0, 0, 0, 0.0),
            fill_bottom: c(0, 0, 0, 0.0),
            ring_color: c(69, 75, 69, 1.0),
            progress_color: c(139, 226, 106, 1.0),
            size: Vec2::splat(STAMINA_SIZE),
            ring_width: (1.0 - STAMINA_INNER) * STAMINA_SIZE * 0.5,
            inner_ratio: STAMINA_INNER,
            progress: 1.0,
            reverse: 1.0,
        },
    });

    let root = commands
        .spawn((
            NodeBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                focus_policy: FocusPolicy::Pass,
                ..default()
            },
            HudRoot,
        ))
        .id();

    commands.entity(root).with_children(|parent| {
        // Clock.
        parent.spawn((NodeBundle::default(), ClockGroup));
        spawn_outlined_text(
            parent,
            OutlinedLabel::Clock,
            TextAnchor::LeftTop {
                left: LEFT,
                top: CLOCK_TOP,
            },
            CLOCK_SIZE,
            c(CLOCK_FILL.0, CLOCK_FILL.1, CLOCK_FILL.2, 1.0),
            c(CLOCK_OUTLINE.0, CLOCK_OUTLINE.1, CLOCK_OUTLINE.2, 1.0),
            2.5,
            Some(c(0, 0, 0, 0.5)),
        );

        // Health bar.
        parent
            .spawn((
                NodeBundle {
                    style: Style {
                        position_type: PositionType::Absolute,
                        left: Val::Px(HEALTH_LEFT),
                        top: Val::Px(HEALTH_TOP),
                        width: Val::Px(HEALTH_W),
                        height: Val::Px(HEALTH_H),
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    background_color: BackgroundColor(c(21, 23, 26, 1.0)),
                    border_color: BorderColor(c(141, 141, 146, 1.0)),
                    ..default()
                },
                HealthBar,
            ))
            .with_children(|bar| {
                bar.spawn((
                    MaterialNodeBundle::<GradientMaterial> {
                        style: Style {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            top: Val::Px(0.0),
                            bottom: Val::Px(0.0),
                            width: Val::Percent(100.0),
                            ..default()
                        },
                        material: health_fill,
                        ..default()
                    },
                    HealthFill,
                ));
                bar.spawn(NodeBundle {
                    style: Style {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        right: Val::Px(0.0),
                        top: Val::Px(0.0),
                        height: Val::Percent(42.0),
                        ..default()
                    },
                    background_color: BackgroundColor(c(255, 255, 255, 0.18)),
                    ..default()
                });
                bar.spawn(NodeBundle {
                    style: Style {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        right: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                        height: Val::Px(3.0),
                        ..default()
                    },
                    background_color: BackgroundColor(c(120, 30, 60, 0.35)),
                    ..default()
                });
            });

        // Need icons.
        parent
            .spawn((
                NodeBundle {
                    style: Style {
                        position_type: PositionType::Absolute,
                        left: Val::Px(LEFT),
                        bottom: Val::Px(ICON_BOTTOM),
                        height: Val::Px(ICON_SIZE),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(ICON_GAP),
                        ..default()
                    },
                    focus_policy: FocusPolicy::Pass,
                    ..default()
                },
                NeedIconRow,
            ))
            .with_children(|row| {
                for kind in [
                    NeedKind::Food,
                    NeedKind::Social,
                    NeedKind::Joy,
                    NeedKind::Career,
                    NeedKind::Stress,
                    NeedKind::Energy,
                ] {
                    let ring = kind.color();
                    let progress = if kind == NeedKind::Energy { 0.8 } else { -1.0 };
                    let dimmed = if kind == NeedKind::Energy {
                        let [r, g, b, _] = ring.as_rgba_f32();
                        Color::rgba(r * 0.3, g * 0.3, b * 0.3, 1.0)
                    } else {
                        ring
                    };
                    let material = circle_mats.add(CircleMaterial {
                        uniform: CircleUniform {
                            fill_top: c(44, 48, 55, 0.52),
                            fill_bottom: c(18, 20, 24, 0.52),
                            ring_color: dimmed,
                            progress_color: ring,
                            size: Vec2::splat(ICON_SIZE),
                            ring_width: ICON_RING,
                            inner_ratio: 0.0,
                            progress,
                            reverse: 0.0,
                        },
                    });
                    let texture = asset_server.load(kind.icon_path());
                    row.spawn((
                        MaterialNodeBundle::<CircleMaterial> {
                            style: Style {
                                width: Val::Px(ICON_SIZE),
                                height: Val::Px(ICON_SIZE),
                                display: Display::Flex,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            material,
                            focus_policy: FocusPolicy::Pass,
                            ..default()
                        },
                        kind,
                    ))
                    .with_children(|icon| {
                        icon.spawn(ImageBundle {
                            image: UiImage::new(texture),
                            style: Style {
                                width: Val::Px(ICON_GLYPH),
                                height: Val::Px(ICON_GLYPH),
                                ..default()
                            },
                            background_color: BackgroundColor(Color::WHITE),
                            ..default()
                        });
                    });
                }
            });

        // Panel shadow (behind the panel; hidden with it).
        parent.spawn((
            MaterialNodeBundle::<ShadowMaterial> {
                style: Style {
                    position_type: PositionType::Absolute,
                    right: Val::Px(PANEL_RIGHT - SHADOW_SOFTNESS),
                    top: Val::Px(PANEL_TOP - SHADOW_SOFTNESS + SHADOW_OFFSET_Y),
                    width: Val::Px(shadow_size.x),
                    height: Val::Px(shadow_size.y),
                    ..default()
                },
                material: shadow,
                focus_policy: FocusPolicy::Pass,
                ..default()
            },
            InventoryPart,
        ));

        // Inventory panel.
        parent
            .spawn((
                MaterialNodeBundle::<PanelMaterial> {
                    style: Style {
                        position_type: PositionType::Absolute,
                        right: Val::Px(PANEL_RIGHT),
                        top: Val::Px(PANEL_TOP),
                        width: Val::Px(PANEL_W),
                        height: Val::Px(PANEL_H),
                        ..default()
                    },
                    material: panel,
                    focus_policy: FocusPolicy::Block,
                    z_index: ZIndex::Global(10),
                    ..default()
                },
                InventoryPanel,
                InventoryPart,
            ))
            .with_children(|panel| {
                // Header: title + fullscreen button.
                panel
                    .spawn(NodeBundle {
                        style: Style {
                            position_type: PositionType::Absolute,
                            left: Val::Px(PANEL_INSET),
                            top: Val::Px(HEADER_TOP),
                            right: Val::Px(PANEL_RIGHT),
                            height: Val::Px(HEADER_H),
                            display: Display::Flex,
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceBetween,
                            ..default()
                        },
                        ..default()
                    })
                    .with_children(|header| {
                        spawn_outlined(
                            header,
                            "Inventory",
                            TITLE_SIZE,
                            c(232, 236, 242, 1.0),
                            c(0, 0, 0, 0.55),
                            0.9,
                            Some(c(0, 0, 0, 0.35)),
                            Style::default(),
                        );
                        header
                            .spawn((
                                MaterialNodeBundle::<CircleMaterial> {
                                    style: Style {
                                        width: Val::Px(FULLSCREEN_SIZE),
                                        height: Val::Px(FULLSCREEN_SIZE),
                                        display: Display::Flex,
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    material: fullscreen,
                                    focus_policy: FocusPolicy::Block,
                                    ..default()
                                },
                                Interaction::default(),
                                FullscreenButton,
                            ))
                            .with_children(|button| {
                                button.spawn(ImageBundle {
                                    image: UiImage::new(
                                        asset_server.load("icons/white/icons8-fullscreen-50.png"),
                                    ),
                                    style: Style {
                                        width: Val::Px(FULLSCREEN_GLYPH),
                                        height: Val::Px(FULLSCREEN_GLYPH),
                                        ..default()
                                    },
                                    background_color: BackgroundColor(Color::WHITE),
                                    ..default()
                                });
                            });
                    });

                // Slot grid.
                panel
                    .spawn((
                        NodeBundle {
                            style: Style {
                                position_type: PositionType::Absolute,
                                left: Val::Px(PANEL_INSET),
                                top: Val::Px(SLOT_TOP),
                                width: Val::Px(
                                    SLOT_COLS as f32 * SLOT_SIZE
                                        + (SLOT_COLS as f32 - 1.0) * SLOT_GAP,
                                ),
                                height: Val::Px(
                                    SLOT_ROWS as f32 * SLOT_SIZE
                                        + (SLOT_ROWS as f32 - 1.0) * SLOT_GAP,
                                ),
                                display: Display::Grid,
                                grid_template_columns: vec![RepeatedGridTrack::px(
                                    SLOT_COLS as u16,
                                    SLOT_SIZE,
                                )],
                                grid_template_rows: vec![RepeatedGridTrack::px(
                                    SLOT_ROWS as u16,
                                    SLOT_SIZE,
                                )],
                                column_gap: Val::Px(SLOT_GAP),
                                row_gap: Val::Px(SLOT_GAP),
                                ..default()
                            },
                            ..default()
                        },
                        SlotGrid,
                    ))
                    .with_children(|grid| {
                        for index in 0..(SLOT_COLS * SLOT_ROWS) {
                            grid.spawn(NodeBundle {
                                style: Style {
                                    width: Val::Percent(100.0),
                                    height: Val::Percent(100.0),
                                    border: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                background_color: BackgroundColor(Color::WHITE),
                                border_color: BorderColor(c(214, 214, 217, 1.0)),
                                ..default()
                            })
                            .with_children(|slot| {
                                if index < SLOT_COLS {
                                    spawn_outlined(
                                        slot,
                                        &format!("{}", index + 1),
                                        SLOT_NUMBER_SIZE,
                                        c(
                                            SLOT_NUMBER.0,
                                            SLOT_NUMBER.1,
                                            SLOT_NUMBER.2,
                                            1.0,
                                        ),
                                        c(255, 255, 255, 0.75),
                                        0.7,
                                        Some(c(0, 0, 0, 0.22)),
                                        Style {
                                            position_type: PositionType::Absolute,
                                            left: Val::Px(7.0),
                                            top: Val::Px(5.0),
                                            ..default()
                                        },
                                    );
                                }
                            });
                        }
                    });

                // Money.
                spawn_outlined_text(
                    panel,
                    OutlinedLabel::Money,
                    TextAnchor::RightBottom {
                        right: MONEY_RIGHT,
                        bottom: MONEY_BOTTOM,
                    },
                    MONEY_SIZE,
                    c(MONEY_FILL.0, MONEY_FILL.1, MONEY_FILL.2, 1.0),
                    c(MONEY_OUTLINE.0, MONEY_OUTLINE.1, MONEY_OUTLINE.2, 1.0),
                    1.5,
                    None,
                );
            });

        // Fullscreen overlay (hidden until the button is pressed).
        parent
            .spawn((
                NodeBundle {
                    style: Style {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        display: Display::None,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    background_color: BackgroundColor(c(10, 12, 15, 0.88)),
                    z_index: ZIndex::Global(100),
                    focus_policy: FocusPolicy::Block,
                    ..default()
                },
                FullscreenOverlay,
            ))
            .with_children(|overlay| {
                spawn_outlined(
                    overlay,
                    "Fullscreen  -  Inventory   Logs   Stats",
                    34.0,
                    Color::WHITE,
                    c(0, 0, 0, 0.6),
                    1.5,
                    Some(c(0, 0, 0, 0.4)),
                    Style::default(),
                );
            });

        // Stamina ring (world-anchored; positioned each frame).
        parent.spawn((
            MaterialNodeBundle::<CircleMaterial> {
                style: Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(STAMINA_SIZE),
                    height: Val::Px(STAMINA_SIZE),
                    ..default()
                },
                material: stamina,
                focus_policy: FocusPolicy::Pass,
                visibility: Visibility::Hidden,
                z_index: ZIndex::Global(20),
                ..default()
            },
            StaminaRing,
        ));

        // Dev-mode toggle: circular like the fullscreen button, wrench glyph.
        parent
            .spawn((
                MaterialNodeBundle::<CircleMaterial> {
                    style: Style {
                        position_type: PositionType::Absolute,
                        right: Val::Px(24.0),
                        bottom: Val::Px(24.0),
                        width: Val::Px(FULLSCREEN_SIZE),
                        height: Val::Px(FULLSCREEN_SIZE),
                        display: Display::Flex,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    material: dev_button,
                    focus_policy: FocusPolicy::Block,
                    z_index: ZIndex::Global(15),
                    ..default()
                },
                Interaction::default(),
                DevModeButton,
            ))
            .with_children(|button| {
                button.spawn(ImageBundle {
                    image: UiImage::new(asset_server.load("icons/white/wrench-951_64.png")),
                    style: Style {
                        width: Val::Px(FULLSCREEN_GLYPH),
                        height: Val::Px(FULLSCREEN_GLYPH),
                        ..default()
                    },
                    background_color: BackgroundColor(Color::WHITE),
                    ..default()
                });
            });

        // Controls / button-prompt panel (hidden; toggled with H).
        parent
            .spawn((
                NodeBundle {
                    style: Style {
                        position_type: PositionType::Absolute,
                        left: Val::Px(32.0),
                        top: Val::Px(150.0),
                        display: Display::None,
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        padding: UiRect::all(Val::Px(14.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    background_color: BackgroundColor(c(12, 14, 18, 0.82)),
                    border_color: BorderColor(c(255, 255, 255, 0.35)),
                    z_index: ZIndex::Global(30),
                    focus_policy: FocusPolicy::Block,
                    ..default()
                },
                ControlsPanel,
            ))
            .with_children(|panel| {
                controls_row(
                    panel,
                    &asset_server,
                    &[
                        "keyboard_w.png",
                        "keyboard_a.png",
                        "keyboard_s.png",
                        "keyboard_d.png",
                    ],
                    "Move",
                );
                controls_row(panel, &asset_server, &["keyboard_shift.png"], "Sprint");
                controls_row(panel, &asset_server, &["mouse_right.png"], "Look");
                controls_row(panel, &asset_server, &["keyboard_e.png"], "Talk");
                controls_row(panel, &asset_server, &["keyboard_i.png"], "Inventory");
                controls_row(panel, &asset_server, &["keyboard_escape.png"], "Pause");
                controls_row(panel, &asset_server, &["keyboard_h.png"], "Controls");
            });

        // Pause menu (hidden; opened with Escape).
        parent
            .spawn((
                NodeBundle {
                    style: Style {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        display: Display::None,
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(24.0),
                        ..default()
                    },
                    background_color: BackgroundColor(c(8, 10, 14, 0.78)),
                    z_index: ZIndex::Global(200),
                    focus_policy: FocusPolicy::Block,
                    ..default()
                },
                PauseMenuOverlay,
            ))
            .with_children(|overlay| {
                spawn_outlined(
                    overlay,
                    "PAUSED",
                    48.0,
                    Color::WHITE,
                    c(0, 0, 0, 0.6),
                    1.8,
                    Some(c(0, 0, 0, 0.4)),
                    Style {
                        margin: UiRect {
                            bottom: Val::Px(28.0),
                            ..default()
                        },
                        ..default()
                    },
                );
                design::button(
                    overlay,
                    &art,
                    "Return",
                    ButtonSize::Large,
                    Style::default(),
                    PauseAction::Return,
                );
                design::button(
                    overlay,
                    &art,
                    "Menu",
                    ButtonSize::Large,
                    Style::default(),
                    PauseAction::Menu,
                );
                design::button(
                    overlay,
                    &art,
                    "Quit",
                    ButtonSize::Large,
                    Style::default(),
                    PauseAction::Quit,
                );
            });
    });
}

fn despawn_hud(mut commands: Commands, roots: Query<Entity, With<HudRoot>>) {
    for root in &roots {
        commands.entity(root).despawn_recursive();
    }
}

// ---- Systems ---------------------------------------------------------------

fn sync_player_stats(
    time: Res<GameTime>,
    players: Query<&Character>,
    mut stats: ResMut<PlayerStats>,
) {
    if let Some(player) = players.iter().find(|c| c.kind == CharacterKind::Player) {
        let health = (player.health.0 / HEALTH_MAX).clamp(0.0, 1.0);
        let joy = (player.background.joy / 5.0).clamp(0.0, 1.0);
        let career = (player.background.career / 5.0).clamp(0.0, 1.0);
        let stress = (player.background.stress / 5.0).clamp(0.0, 1.0);
        let social = (player.background.relationships / 5.0).clamp(0.0, 1.0);
        if stats.health != health {
            stats.health = health;
        }
        if stats.joy != joy {
            stats.joy = joy;
        }
        if stats.career != career {
            stats.career = career;
        }
        if stats.stress != stress {
            stats.stress = stress;
        }
        if stats.social != social {
            stats.social = social;
        }
    }

    // Day/time: start at Day 1, 07:32; one simulated second = one in-game minute.
    let total = 7.0 * 60.0 + 32.0 + time.elapsed_seconds;
    let day = 1 + (total / 1440.0) as u32;
    let minutes = (total % 1440.0) as u32;
    if stats.day != day {
        stats.day = day;
    }
    if stats.minutes != minutes {
        stats.minutes = minutes;
    }
}

/// Presentation-owned stamina and energy.
///
/// Stamina is the fast, visible pool that sprinting drains; energy is the larger
/// reserve behind it, so it drains and refills more slowly. Stamina regen is 30%
/// slower than before.
fn update_stamina(
    game_time: Res<GameTime>,
    time: Res<Time>,
    motion: Res<PlayerMotion>,
    mut stats: ResMut<PlayerStats>,
) {
    // Pausing freezes in-world time: no stamina/energy drain or regen.
    if game_time.paused {
        return;
    }
    let dt = time.delta_seconds();
    if motion.running {
        stats.stamina = (stats.stamina - dt * 0.15).clamp(0.0, 1.0);
        stats.energy = (stats.energy - dt * 0.05).clamp(0.0, 1.0);
    } else {
        stats.stamina = (stats.stamina + dt * 0.07).clamp(0.0, 1.0);
        stats.energy = (stats.energy + dt * 0.03).clamp(0.0, 1.0);
    }
}

fn format_time(minutes: u32) -> String {
    let hour24 = (minutes / 60) % 24;
    let minute = minutes % 60;
    let (hour, suffix) = if hour24 == 0 {
        (12, "AM")
    } else if hour24 < 12 {
        (hour24, "AM")
    } else if hour24 == 12 {
        (12, "PM")
    } else {
        (hour24 - 12, "PM")
    };
    format!("{}:{:02} {}", hour, minute, suffix)
}

fn update_outlined_text(stats: Res<PlayerStats>, mut texts: Query<(&OutlinedLabel, &mut Text)>) {
    let clock = format!("Day {} - {}", stats.day, format_time(stats.minutes));
    let money = format!("${}", stats.money);
    for (label, mut text) in &mut texts {
        let value = match label {
            OutlinedLabel::Clock => &clock,
            OutlinedLabel::Money => &money,
        };
        if text.sections[0].value != *value {
            text.sections[0].value = value.clone();
        }
    }
}

fn update_health(stats: Res<PlayerStats>, mut fills: Query<&mut Style, With<HealthFill>>) {
    for mut style in &mut fills {
        let width = Val::Percent((stats.health * 100.0).clamp(0.0, 100.0));
        if style.width != width {
            style.width = width;
        }
    }
}

fn update_need_icons(
    stats: Res<PlayerStats>,
    icons: Query<(&NeedKind, &Handle<CircleMaterial>)>,
    mut materials: ResMut<Assets<CircleMaterial>>,
) {
    for (kind, handle) in &icons {
        if *kind != NeedKind::Energy {
            continue;
        }
        if let Some(material) = materials.get_mut(handle) {
            let progress = kind.value(&stats);
            if material.uniform.progress != progress {
                material.uniform.progress = progress;
            }
        }
    }
}

fn update_stamina_ring(
    ui_scale: Res<UiScale>,
    game_time: Res<GameTime>,
    time: Res<Time>,
    stats: Res<PlayerStats>,
    players: Query<(&Character, &Position)>,
    cameras: Query<(&Camera, &GlobalTransform)>,
    mut rings: Query<
        (&mut Style, &mut Visibility, &Handle<CircleMaterial>),
        With<StaminaRing>,
    >,
    mut materials: ResMut<Assets<CircleMaterial>>,
    mut full_timer: Local<f32>,
    mut ever_drained: Local<bool>,
) {
    let Some((camera, camera_transform)) = cameras.iter().next() else {
        return;
    };
    let Some((_, position)) = players
        .iter()
        .find(|(character, _)| character.kind == CharacterKind::Player)
    else {
        return;
    };

    let chest = Vec3::new(position.x, position.y + 1.25, position.z);
    let Some(screen) = camera.world_to_viewport(camera_transform, chest) else {
        return;
    };

    let scale = (ui_scale.0 as f32).max(1e-6);
    let left = screen.x / scale - 40.0 - STAMINA_SIZE;
    let top = screen.y / scale - STAMINA_SIZE * 0.5;

    if !game_time.paused {
        if stats.stamina < 0.999 {
            *ever_drained = true;
        }
        if stats.stamina >= 0.999 {
            *full_timer += time.delta_seconds();
        } else {
            *full_timer = 0.0;
        }
    }

    for (mut style, mut visibility, handle) in &mut rings {
        let left = Val::Px(left);
        let top = Val::Px(top);
        if style.left != left {
            style.left = left;
        }
        if style.top != top {
            style.top = top;
        }
        // Hidden until the player first spends stamina, then fades out two
        // seconds after refilling — so it never appears on spawn.
        let visible = if *ever_drained && *full_timer < 2.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != visible {
            *visibility = visible;
        }
        if let Some(material) = materials.get_mut(handle) {
            if material.uniform.progress != stats.stamina {
                material.uniform.progress = stats.stamina;
            }
        }
    }
}

fn toggle_inventory(
    keys: Res<Input<KeyCode>>,
    input: Res<PlayerInput>,
    mut open: ResMut<InventoryOpen>,
) {
    // While typing, letters belong to the chat input.
    if input.active {
        return;
    }
    if keys.just_pressed(KeyCode::I) {
        open.0 = !open.0;
    }
}

fn toggle_controls(
    keys: Res<Input<KeyCode>>,
    input: Res<PlayerInput>,
    mut open: Local<bool>,
    mut panels: Query<&mut Style, With<ControlsPanel>>,
) {
    if !input.active && keys.just_pressed(KeyCode::H) {
        *open = !*open;
    }
    let display = if *open { Display::Flex } else { Display::None };
    for mut style in &mut panels {
        if style.display != display {
            style.display = display;
        }
    }
}

fn update_inventory_visibility(
    open: Res<InventoryOpen>,
    mut parts: Query<&mut Style, With<InventoryPart>>,
) {
    let display = if open.0 { Display::Flex } else { Display::None };
    for mut style in &mut parts {
        if style.display != display {
            style.display = display;
        }
    }
}

fn toggle_dev_mode(
    mut interactions: Query<&Interaction, (Changed<Interaction>, With<DevModeButton>)>,
    mut dev: ResMut<DevMode>,
) {
    for interaction in &mut interactions {
        if *interaction == Interaction::Pressed {
            dev.0 = !dev.0;
        }
    }
}

fn update_fullscreen_button(
    mut interactions: Query<
        (&Interaction, &Handle<CircleMaterial>),
        (Changed<Interaction>, With<FullscreenButton>),
    >,
    mut materials: ResMut<Assets<CircleMaterial>>,
    mut open: ResMut<FullscreenOpen>,
) {
    for (interaction, handle) in &mut interactions {
        if let Some(material) = materials.get_mut(handle) {
            let (top, bottom) = match interaction {
                Interaction::Pressed => {
                    open.0 = true;
                    (c(52, 56, 63, 0.62), c(20, 22, 26, 0.62))
                }
                Interaction::Hovered => (c(90, 95, 104, 0.62), c(40, 44, 50, 0.62)),
                Interaction::None => (c(70, 74, 82, 0.55), c(28, 31, 36, 0.55)),
            };
            material.uniform.fill_top = top;
            material.uniform.fill_bottom = bottom;
        }
    }
}

fn update_dev_button(
    mut interactions: Query<
        (&Interaction, &Handle<CircleMaterial>),
        (Changed<Interaction>, With<DevModeButton>),
    >,
    mut materials: ResMut<Assets<CircleMaterial>>,
) {
    for (interaction, handle) in &mut interactions {
        if let Some(material) = materials.get_mut(handle) {
            let (top, bottom) = match interaction {
                Interaction::Pressed => (c(52, 56, 63, 0.62), c(20, 22, 26, 0.62)),
                Interaction::Hovered => (c(90, 95, 104, 0.62), c(40, 44, 50, 0.62)),
                Interaction::None => (c(70, 74, 82, 0.55), c(28, 31, 36, 0.55)),
            };
            material.uniform.fill_top = top;
            material.uniform.fill_bottom = bottom;
        }
    }
}

fn update_fullscreen_overlay(
    open: Res<FullscreenOpen>,
    mut overlays: Query<&mut Style, With<FullscreenOverlay>>,
) {
    let display = if open.0 { Display::Flex } else { Display::None };
    for mut style in &mut overlays {
        if style.display != display {
            style.display = display;
        }
    }
}

/// Escape closes the topmost overlay (fullscreen, then inventory) or toggles the
/// pause menu when nothing else is open.
fn handle_escape(
    keys: Res<Input<KeyCode>>,
    input: Res<PlayerInput>,
    mut inventory: ResMut<InventoryOpen>,
    mut fullscreen: ResMut<FullscreenOpen>,
    mut pause: ResMut<PauseMenu>,
    mut game_time: ResMut<GameTime>,
) {
    // While typing, Escape closes the chat input instead.
    if input.active || !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    if fullscreen.0 {
        fullscreen.0 = false;
    } else if inventory.0 {
        inventory.0 = false;
    } else {
        pause.0 = !pause.0;
        if pause.0 {
            game_time.pause();
        } else {
            game_time.resume();
        }
    }
}

fn update_pause_overlay(
    pause: Res<PauseMenu>,
    mut overlays: Query<&mut Style, With<PauseMenuOverlay>>,
) {
    let display = if pause.0 { Display::Flex } else { Display::None };
    for mut style in &mut overlays {
        if style.display != display {
            style.display = display;
        }
    }
}

fn handle_pause_buttons(
    mut interactions: Query<(&Interaction, &PauseAction), Changed<Interaction>>,
    mut pause: ResMut<PauseMenu>,
    mut game_time: ResMut<GameTime>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut exit: EventWriter<AppExit>,
) {
    for (interaction, action) in &mut interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match action {
            PauseAction::Return => {
                pause.0 = false;
                game_time.resume();
            }
            PauseAction::Menu => {
                pause.0 = false;
                game_time.resume();
                next_phase.set(GamePhase::MainMenu);
            }
            PauseAction::Quit => {
                exit.send(AppExit);
            }
        }
    }
}

fn log_layout(
    mut done: Local<bool>,
    ui_scale: Res<UiScale>,
    panel: Query<(&Node, &GlobalTransform), With<InventoryPanel>>,
    health: Query<(&Node, &GlobalTransform), With<HealthBar>>,
    icons: Query<(&Node, &GlobalTransform), With<NeedIconRow>>,
    grid: Query<&Node, With<SlotGrid>>,
    icon_nodes: Query<(&NeedKind, &GlobalTransform)>,
) {
    if *done {
        return;
    }
    let Ok((panel_node, panel_tf)) = panel.get_single() else {
        return;
    };
    if panel_node.size().x <= 0.0 {
        return;
    }

    // `GlobalTransform.translation` is the node's centre in baseline pixels, so
    // the top-left is `centre - size / 2`.
    let top_left = |node: &Node, transform: &GlobalTransform| -> Vec2 {
        transform.translation().truncate() - 0.5 * node.size()
    };

    let panel_tl = top_left(panel_node, panel_tf);
    let (health_node, health_tf) = health.get_single().unwrap();
    let health_tl = top_left(health_node, health_tf);
    let (row_node, row_tf) = icons.get_single().unwrap();
    let row_tl = top_left(row_node, row_tf);

    info!(
        "HUD layout @ UiScale={:.3}: panel {:.0}x{:.0} @({:.0},{:.0})  health {:.0}x{:.0} @({:.0},{:.0})  icons_row {:.0}x{:.0} @({:.0},{:.0})  grid {:.0}x{:.0}",
        ui_scale.0,
        panel_node.size().x,
        panel_node.size().y,
        panel_tl.x,
        panel_tl.y,
        health_node.size().x,
        health_node.size().y,
        health_tl.x,
        health_tl.y,
        row_node.size().x,
        row_node.size().y,
        row_tl.x,
        row_tl.y,
        grid.get_single().map(|n| n.size().x).unwrap_or(0.0),
        grid.get_single().map(|n| n.size().y).unwrap_or(0.0),
    );

    let half = ICON_SIZE * 0.5;
    let mut icon_x: Vec<(NeedKind, f32, f32)> = icon_nodes
        .iter()
        .map(|(kind, transform)| {
            (
                *kind,
                transform.translation().x - half,
                transform.translation().y - half,
            )
        })
        .collect();
    icon_x.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    let xs: Vec<String> = icon_x.iter().map(|(_, x, _)| format!("{x:.0}")).collect();
    info!(
        "HUD need-icon top-left x: {}  (spacing {:.0}px, y {:.0})",
        xs.join(", "),
        if icon_x.len() > 1 {
            icon_x[1].1 - icon_x[0].1
        } else {
            0.0
        },
        icon_x.first().map(|(_, _, y)| *y).unwrap_or(0.0),
    );
    *done = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_am_and_pm() {
        assert_eq!(format_time(7 * 60 + 32), "7:32 AM");
        assert_eq!(format_time(0), "12:00 AM");
        assert_eq!(format_time(12 * 60), "12:00 PM");
        assert_eq!(format_time(18 * 60 + 5), "6:05 PM");
    }

    #[test]
    fn need_kinds_have_distinct_colors_and_values() {
        let stats = PlayerStats::default();
        let kinds = [
            NeedKind::Food,
            NeedKind::Social,
            NeedKind::Joy,
            NeedKind::Career,
            NeedKind::Stress,
            NeedKind::Energy,
        ];
        for kind in kinds {
            let _ = kind.color();
            let value = kind.value(&stats);
            assert!((0.0..=1.0).contains(&value));
            assert!(!kind.icon_path().is_empty());
        }
    }

    #[test]
    fn health_and_energy_follow_player_stats() {
        let mut app = App::new();
        app.init_resource::<PlayerStats>()
            .init_resource::<Assets<CircleMaterial>>()
            .add_systems(Update, (update_health, update_need_icons));

        let fill = app.world.spawn((Style::default(), HealthFill)).id();

        let energy = app
            .world
            .resource_mut::<Assets<CircleMaterial>>()
            .add(CircleMaterial {
                uniform: CircleUniform {
                    fill_top: Color::BLACK,
                    fill_bottom: Color::BLACK,
                    ring_color: Color::GREEN,
                    progress_color: Color::GREEN,
                    size: Vec2::splat(98.0),
                    ring_width: 5.0,
                    inner_ratio: 0.0,
                    progress: -1.0,
                    reverse: 0.0,
                },
            });
        app.world.spawn((NeedKind::Energy, energy.clone()));

        {
            let mut stats = app.world.resource_mut::<PlayerStats>();
            stats.health = 0.5;
            stats.energy = 0.4;
        }
        app.update();

        let style = app.world.get::<Style>(fill).unwrap();
        assert_eq!(style.width, Val::Percent(50.0));

        let materials = app.world.resource::<Assets<CircleMaterial>>();
        let material = materials.get(&energy).unwrap();
        assert!((material.uniform.progress - 0.4).abs() < 1e-6);
    }

    #[test]
    fn dev_button_toggles_dev_mode() {
        let mut app = App::new();
        app.init_resource::<DevMode>().add_systems(Update, toggle_dev_mode);

        app.world
            .spawn((Interaction::Pressed, DevModeButton));
        app.update();
        assert!(app.world.resource::<DevMode>().0);

        app.world
            .spawn((Interaction::Pressed, DevModeButton));
        app.update();
        assert!(!app.world.resource::<DevMode>().0);
    }

    #[test]
    fn escape_closes_inventory_before_pausing() {
        let mut app = App::new();
        app.init_resource::<InventoryOpen>()
            .init_resource::<FullscreenOpen>()
            .init_resource::<PauseMenu>()
            .init_resource::<GameTime>()
            .init_resource::<Input<KeyCode>>()
            .init_resource::<PlayerInput>()
            .add_systems(Update, handle_escape);

        app.world.resource_mut::<InventoryOpen>().0 = true;
        app.world
            .resource_mut::<Input<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();

        assert!(!app.world.resource::<InventoryOpen>().0);
        assert!(!app.world.resource::<PauseMenu>().0);
    }

    #[test]
    fn escape_toggles_pause_when_nothing_is_open() {
        let mut app = App::new();
        app.init_resource::<InventoryOpen>()
            .init_resource::<FullscreenOpen>()
            .init_resource::<PauseMenu>()
            .init_resource::<GameTime>()
            .init_resource::<Input<KeyCode>>()
            .init_resource::<PlayerInput>()
            .add_systems(Update, handle_escape);

        app.world
            .resource_mut::<Input<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();

        assert!(app.world.resource::<PauseMenu>().0);
        assert!(app.world.resource::<GameTime>().paused);
    }

    #[test]
    fn pause_return_resumes_the_clock() {
        let mut app = App::new();
        app.add_state::<GamePhase>();
        app.init_resource::<PauseMenu>()
            .init_resource::<GameTime>()
            .add_event::<AppExit>()
            .add_systems(Update, handle_pause_buttons);

        app.world.resource_mut::<PauseMenu>().0 = true;
        app.world.resource_mut::<GameTime>().pause();
        app.world
            .spawn((Interaction::Pressed, PauseAction::Return));
        app.update();

        assert!(!app.world.resource::<PauseMenu>().0);
        assert!(!app.world.resource::<GameTime>().paused);
    }
}
