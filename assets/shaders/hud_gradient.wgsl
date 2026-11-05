//! Vertical 3-stop gradient (health-bar fill, edge bands).
#import bevy_ui::ui_vertex_output::UiVertexOutput

struct GradientUniform {
    top_color: vec4<f32>,
    mid_color: vec4<f32>,
    bottom_color: vec4<f32>,
}

@group(1) @binding(0) var<uniform> grad: GradientUniform;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    var col: vec4<f32>;
    if (in.uv.y < 0.5) {
        col = mix(grad.top_color, grad.mid_color, in.uv.y * 2.0);
    } else {
        col = mix(grad.mid_color, grad.bottom_color, (in.uv.y - 0.5) * 2.0);
    }
    return col;
}
