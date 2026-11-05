//! Rounded-rect panel: 3-stop vertical gradient + border, via a UI material.
#import bevy_ui::ui_vertex_output::UiVertexOutput

struct PanelUniform {
    size: vec2<f32>,
    radius: f32,
    border_width: f32,
    top_color: vec4<f32>,
    mid_color: vec4<f32>,
    bottom_color: vec4<f32>,
    border_color: vec4<f32>,
}

@group(1) @binding(0) var<uniform> panel: PanelUniform;

fn sd_rounded_rect(p: vec2<f32>, half: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv - vec2<f32>(0.5)) * panel.size;
    let half = panel.size * 0.5;
    let d = sd_rounded_rect(p, half, panel.radius);

    // Vertical 3-stop gradient.
    var col: vec4<f32>;
    if (in.uv.y < 0.5) {
        col = mix(panel.top_color, panel.mid_color, in.uv.y * 2.0);
    } else {
        col = mix(panel.mid_color, panel.bottom_color, (in.uv.y - 0.5) * 2.0);
    }

    // Border band just inside the edge.
    let b = smoothstep(-panel.border_width - 1.0, -panel.border_width, d);
    col = mix(col, panel.border_color, b);

    // Anti-aliased outer edge (~1px).
    let aa = 1.0 - smoothstep(-1.0, 0.0, d);
    col.a *= aa;
    return col;
}
