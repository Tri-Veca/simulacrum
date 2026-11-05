//! Soft rounded-rect drop shadow, via a UI material.
#import bevy_ui::ui_vertex_output::UiVertexOutput

struct ShadowUniform {
    size: vec2<f32>,
    radius: f32,
    softness: f32,
    color: vec4<f32>,
}

@group(1) @binding(0) var<uniform> shadow: ShadowUniform;

fn sd_rounded_rect(p: vec2<f32>, half: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv - vec2<f32>(0.5)) * shadow.size;
    let half = max(shadow.size * 0.5 - vec2<f32>(shadow.softness), vec2<f32>(0.0));
    let d = sd_rounded_rect(p, half, shadow.radius);
    let a = 1.0 - smoothstep(0.0, max(shadow.softness, 1.0), d);
    var col = shadow.color;
    col.a *= a;
    return col;
}
