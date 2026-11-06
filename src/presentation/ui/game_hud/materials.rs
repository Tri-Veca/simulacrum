//! `UiMaterial`s for the polished HUD.
//!
//! Bevy 0.12 has no built-in background gradients, border radius, or box
//! shadows, so these four small WGSL materials provide them:
//! - [`PanelMaterial`]  — rounded rect, 3-stop vertical gradient, border.
//! - [`CircleMaterial`] — disc / ring / conic progress (icons, button, stamina).
//! - [`GradientMaterial`] — vertical 3-stop gradient (health fill).
//! - [`ShadowMaterial`] — soft rounded-rect drop shadow.
//!
//! Colours are `Color` uniforms: Bevy's `ShaderType for Color` converts to linear
//! (matching the UI pipeline, which extracts `as_linear_rgba_f32`).

// The `ShaderType` derive emits a per-field `check` helper that is unused when
// the struct is only consumed through `AsBindGroup`; silence that quirk.
#![allow(dead_code)]

use bevy::asset::Asset;
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, ShaderRef, ShaderType};

/// Rounded-rect panel with a vertical gradient and border.
#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub struct PanelMaterial {
    #[uniform(0)]
    pub uniform: PanelUniform,
}

#[derive(ShaderType, Debug, Clone)]
pub struct PanelUniform {
    pub size: Vec2,
    pub radius: f32,
    pub border_width: f32,
    pub top_color: Color,
    pub mid_color: Color,
    pub bottom_color: Color,
    pub border_color: Color,
}

impl UiMaterial for PanelMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/hud_panel.wgsl".into()
    }
}

/// Disc / ring / conic-arc used for need icons, the fullscreen button, and the
/// stamina ring.
#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub struct CircleMaterial {
    #[uniform(0)]
    pub uniform: CircleUniform,
}

#[derive(ShaderType, Debug, Clone)]
pub struct CircleUniform {
    pub fill_top: Color,
    pub fill_bottom: Color,
    pub ring_color: Color,
    pub progress_color: Color,
    pub size: Vec2,
    pub ring_width: f32,
    pub inner_ratio: f32,
    /// Filled fraction, or a negative value for a solid (non-conic) ring.
    pub progress: f32,
    /// `1.0` fills from `1 - progress` to 1 (stamina); `0.0` fills from 0.
    pub reverse: f32,
}

impl UiMaterial for CircleMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/hud_circle.wgsl".into()
    }
}

/// Vertical 3-stop gradient.
#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub struct GradientMaterial {
    #[uniform(0)]
    pub uniform: GradientUniform,
}

#[derive(ShaderType, Debug, Clone)]
pub struct GradientUniform {
    pub top_color: Color,
    pub mid_color: Color,
    pub bottom_color: Color,
}

impl UiMaterial for GradientMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/hud_gradient.wgsl".into()
    }
}

/// Soft rounded-rect drop shadow.
#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub struct ShadowMaterial {
    #[uniform(0)]
    pub uniform: ShadowUniform,
}

#[derive(ShaderType, Debug, Clone)]
pub struct ShadowUniform {
    pub size: Vec2,
    pub radius: f32,
    pub softness: f32,
    pub color: Color,
}

impl UiMaterial for ShadowMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/hud_shadow.wgsl".into()
    }
}
