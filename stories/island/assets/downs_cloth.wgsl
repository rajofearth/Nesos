#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> weave: f32;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, front);
    let hair = select(vec3<f32>(0.041,0.019,0.011), vec3<f32>(0.535,0.512,0.472), weave > 1.5);
    let strand = 0.90 + 0.10 * sin(in.uv.x * 29.0);
    pbr.material.base_color = vec4<f32>(hair * in.color.rgb * strand, 1.0);
    pbr.material.perceptual_roughness = 0.54;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
