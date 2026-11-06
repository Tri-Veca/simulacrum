//! Circle / ring / conic-arc, via a UI material.
//!
//! Covers: need-icon discs (filled centre + solid ring), the fullscreen button
//! (filled disc + thin border), the energy icon (conic progress ring), and the
//! stamina ring (transparent centre + track/fill arcs).
#import bevy_ui::ui_vertex_output::UiVertexOutput

struct CircleUniform {
    fill_top: vec4<f32>,
    fill_bottom: vec4<f32>,
    ring_color: vec4<f32>,
    progress_color: vec4<f32>,
    size: vec2<f32>,
    ring_width: f32,
    inner_ratio: f32,
    progress: f32,
    reverse: f32,
}

@group(1) @binding(0) var<uniform> circle: CircleUniform;

fn angle01(p: vec2<f32>) -> f32 {
    // 0 at 12 o'clock, clockwise, normalised to 0..1.
    var a = atan2(p.x, -p.y);
    if (a < 0.0) {
        a = a + 6.28318530718;
    }
    return a / 6.28318530718;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv - vec2<f32>(0.5)) * circle.size;
    let radius_px = max(min(circle.size.x, circle.size.y) * 0.5, 1.0);
    let r = length(p) / radius_px; // 0 at centre, 1 at the outer edge
    let px = 1.0 / radius_px;      // one pixel in radius units

    if (r > 1.0) {
        return vec4<f32>(0.0);
    }

    let inner = circle.inner_ratio;
    let ring_inner = 1.0 - circle.ring_width / radius_px;

    var col = vec4<f32>(0.0);
    if (r < inner) {
        // Transparent hole (stamina ring).
        return vec4<f32>(0.0);
    } else if (r < ring_inner) {
        // Centre disc (need icons / button) with a subtle vertical gradient.
        col = mix(circle.fill_top, circle.fill_bottom, in.uv.y);
    } else {
        // Ring band.
        if (circle.progress >= 0.0) {
            let t = angle01(p);
            var filled: bool;
            if (circle.reverse > 0.5) {
                filled = t >= (1.0 - circle.progress);
            } else {
                filled = t < circle.progress;
            }
            col = select(circle.ring_color, circle.progress_color, filled);
        } else {
            col = circle.ring_color;
        }
    }

    // Anti-aliased outer + inner edges.
    var alpha = 1.0 - smoothstep(1.0 - px, 1.0, r);
    if (inner > 0.0) {
        alpha *= smoothstep(inner - px, inner, r);
    }
    col.a *= alpha;
    return col;
}
