#import bevy_pbr::{
    mesh_view_bindings::{view,globals},
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting,main_pass_post_lighting_processing}
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var gravel: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var ground_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var stone: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var litter: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var moss_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var turf_map: texture_2d<f32>;
fn h(p:vec2<f32>)->f32{
 let a=fract(p.xyx*vec3(0.1031,0.103,0.0973));
 let b=a+dot(a,a.yzx+33.33);
 return fract((b.x+b.y)*b.z);
}
fn n(p:vec2<f32>)->f32{
 let i=floor(p);let f=fract(p);let u=f*f*(3.-2.*f);
 return mix(mix(h(i),h(i+vec2(1.,0.)),u.x),mix(h(i+vec2(0.,1.)),h(i+1.),u.x),u.y);
}
fn shade(pos:vec3<f32>)->f32{
 let cell=pos.xz*0.016-vec2(0.035,0.012)*globals.time+vec2(0.,-1.17);
 return 1.-0.34*smoothstep(0.38,0.68,n(cell)*0.67+n(cell*2.1)*0.33);
}
@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
 var pbr=pbr_input_from_standard_material(in,front);
 let p=in.world_position.xyz;
 if view.world_position.y<0. && p.y<0. {discard;}
 let bank=textureSample(gravel,ground_sampler,p.xz*0.43).rgb;
 let rock=textureSample(stone,ground_sampler,(p.xz+vec2(p.y*0.35,p.y*0.55))*0.19).rgb;
 let needles=textureSample(litter,ground_sampler,p.xz*0.32).rgb;
 let breakup=bank.r*0.34+needles.g*0.27;
 let wet=1.-smoothstep(0.02,0.36,p.y-breakup);
 let slope=1.-smoothstep(0.68,0.94,in.world_normal.y-breakup*0.28);
 let turf=textureSample(turf_map,ground_sampler,p.xz*0.21).rgb;
 let moss=textureSample(moss_map,ground_sampler,p.xz*0.39).rgb;
 let soil=mix(mix(pbr.material.base_color.rgb,turf*0.71,0.48),needles*0.51,in.color.b*0.68);
 let meadow=mix(soil,turf*vec3(0.66,0.84,0.48),smoothstep(0.22,0.65,p.y)*(0.44+0.22*sin(p.x*0.35+p.z*0.4)));
 // Match the 38-65 m blade fade without a second set of grass meshes.
 let far=smoothstep(18.,54.,distance(view.world_position.xz,p.xz));
 let dry=in.color.a;
 let cover=mix(vec3(0.028,0.069,0.021),vec3(0.154,0.141,0.055),dry);
 // Keep patches of low vegetation visible beyond the blade range.
 let clumps=textureSample(turf_map,ground_sampler,p.xz*0.52+needles.rg*0.09).rgb;
 let tufts=smoothstep(0.08,0.36,clumps.g*0.8+turf.g*0.45+needles.g*0.21);
 let grass=cover*(0.42+0.88*turf.g+0.36*in.color.b+0.92*tufts);
 let soil_cover=mix(meadow,grass,far*0.89);
 let cliff=mix(rock*0.59,moss*0.72,max(in.color.b,far*0.54));
 let surface=mix(mix(soil_cover,mix(bank*0.38,moss*vec3(0.41,0.58,0.29),smoothstep(0.,0.23,p.y)),wet),cliff,slope*(1.-far*0.25*smoothstep(0.64,0.93,in.world_normal.y)));
 pbr.material.base_color=vec4(shade(p)*surface*(1.-0.43*wet),1.);
 pbr.material.perceptual_roughness=0.96-0.42*wet;
 var out:FragmentOutput;
 out.color=main_pass_post_lighting_processing(pbr,apply_pbr_lighting(pbr));
 return out;
}
