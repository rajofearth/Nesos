#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> sun: vec4<f32>;

// Stagger overlapping dabs along the plane of a static surface.
fn pigment(p: vec3<f32>) -> f32 {
    var v = fract(p * vec3<f32>(0.1031,0.11369,0.13787));
    v += dot(v,v.yzx + 19.19);
    return fract((v.x+v.y)*v.z);
}
fn wash(p: vec3<f32>) -> f32 {
    let i=floor(p);
    let t=smoothstep(vec3<f32>(0.11),vec3<f32>(0.89),fract(p));
    let x=vec3<f32>(1.,0.,0.);
    let y=x.zxy;
    let z=x.yzx;
    return mix(mix(mix(pigment(i),pigment(i+x),t.x),mix(pigment(i+y),pigment(i+y+x),t.x),t.y),
        mix(mix(pigment(i+z),pigment(i+z+x),t.x),mix(pigment(i+y+z),pigment(i+y+x+z),t.x),t.y),t.z)-0.5;
}
@fragment
fn fragment(v:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
    var s=pbr_input_from_standard_material(v,front);
    s.material.base_color=alpha_discard(s.material,s.material.base_color);
    let p=v.world_position.xyz;
    let tooth=vec3<f32>(p.x+0.25*p.z,p.y+0.19*p.x-0.11*p.z,p.z-0.27*p.x);
    let footprint=max(length(dpdx(p)),length(dpdy(p)));
    let strokes=wash(tooth*vec3<f32>(7.,32.,9.))*(1.-smoothstep(0.012,0.045,footprint));
    let grain=wash(tooth*vec3<f32>(32.,160.,44.))*(1.-smoothstep(0.002,0.009,footprint));
    let broken=wash(tooth*vec3<f32>(3.5,9.,4.)+strokes*0.21);
    let tint=wash(p*2.8)*0.75+broken+strokes*0.86+grain*0.42;
    let albedo=s.material.base_color.rgb;
    let grey=dot(albedo,vec3<f32>(0.2126,0.7152,0.0722));
    let paint=max(vec3<f32>(0.),mix(vec3<f32>(grey),albedo,1.16))*(1.+tint*vec3<f32>(0.34,0.30,0.23));
    s.material.base_color=vec4<f32>(paint,s.material.base_color.a);
    s.material.perceptual_roughness=max(s.material.perceptual_roughness,0.64);
    let lit=apply_pbr_lighting(s);
    let value=dot(lit.rgb,vec3<f32>(0.2126,0.7152,0.0722))/max(grey,0.04);
    let light=smoothstep(0.09,0.48,value+0.06*strokes);
    let plane=smoothstep(-0.14,0.42,dot(s.N,sun.xyz)+0.09*tint);
    let shadow=vec3<f32>(0.71,0.88,1.24);
    let warm=vec3<f32>(1.10,1.03,0.94);
    let color=lit.rgb*mix(shadow,warm,light*plane)+paint*vec3<f32>(0.055,0.074,0.135)*(1.-light);
    var out:FragmentOutput;
    out.color=main_pass_post_lighting_processing(s,vec4<f32>(color,lit.a));
    return out;
}
