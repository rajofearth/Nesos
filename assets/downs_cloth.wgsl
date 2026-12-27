#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> weave: f32;

fn grain(cell: vec2<f32>) -> f32 {
    let p = fract(vec3<f32>(cell.xyx) * vec3<f32>(0.1031, 0.11369, 0.13787));
    let q = p + dot(p, p.yzx + 19.19);
    return fract((q.x + q.y) * q.z);
}

fn thread(x: f32, width: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(width-aa, width+aa, abs(x));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, front);
    let layer = floor(in.uv.x * 0.5);
    let uv = in.uv - vec2<f32>(2.0 * layer, 0.0);
    let size = select(vec2<f32>(0.83, 1.0), vec2<f32>(1.52, 0.31), layer > 0.5);
    let st = uv * size;
    let pixel = max(fwidth(st), vec2<f32>(0.0001));
    // Two-over-two twill. Fade below pixel scale before the yarn aliases.
    let grid = st * 370.0;
    let over = fract((floor(grid.x) - floor(grid.y))*0.25) < 0.5;
    let yarn = select(grid.x, grid.y, over);
    let twist = cos(6.283185 * yarn) * (1.0-smoothstep(0.0009, 0.0036, max(pixel.x, pixel.y)));
    let fleck = grain(floor(st*236.0)) - 0.5;
    let fuzz = grain(floor(st*89.0)) - 0.5;
    let relief = weave * (twist*0.15 + fleck*0.19 + fuzz*0.13);
    var dye = select(vec3<f32>(0.063,0.135,0.133), vec3<f32>(0.115,0.201,0.189), layer > 0.5);
    if layer > 1.5 { dye = vec3<f32>(0.41,0.115,0.043); }
    let hem = min(min(uv.x,1.0-uv.x)*size.x, (1.0-uv.y)*size.y);
    let aa = clamp(fwidth(hem)*0.56, 0.0007, 0.005);
    let dist = abs(fract((st.x+st.y)*25.0)-0.5);
    let diamonds = thread(abs(hem-0.025) - dist*0.018, 0.0017, aa);
    let braid = max(thread(hem-0.009, 0.003, aa), thread(hem-0.041,0.0015,aa));
    let stitch = max(braid, diamonds*0.82);
    let band = 1.0-smoothstep(0.043,0.047,hem);
    if layer < 1.5 {
        dye = mix(dye*(1.0-0.58*band), vec3<f32>(0.57,0.34,0.12), stitch);
    }
    if layer > 3.5 {
        dye = vec3<f32>(0.083,0.161,0.146);
    } else if layer > 2.5 {
        dye = vec3<f32>(0.058,0.027,0.015)*(0.86+0.14*sin(uv.x*29.0));
    }
    pbr.material.base_color = vec4<f32>(dye * in.color.rgb * (1.0+relief), 1.0);
    pbr.material.perceptual_roughness = clamp(0.94+relief*0.24,0.83,1.0);
    // Wool scatters into shadowed creases too. Limit sudden grazing highlights
    // when a fold flips its normal at the silhouette of a double-sided panel.
    let diffuse = pbr.material.base_color.rgb;
    let lit = apply_pbr_lighting(pbr);
    let radiance = clamp(lit.rgb, diffuse*vec3<f32>(0.09,0.12,0.16), diffuse*1.45);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, vec4<f32>(radiance,1.0));
    return out;
}
