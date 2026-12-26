#import bevy_pbr::{
    mesh_view_bindings::{view,globals,fog},
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::apply_pbr_lighting,
    fog::exponential_fog
}
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var clouds: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var cloud_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var<uniform> sky_state: vec4<f32>;
fn shade(pos: vec3<f32>) -> f32 {
    let density = textureSampleLevel(clouds, cloud_sampler, pos.xz / 512.0 - sky_state.xy, 0.0).r;
    return 1.0 - 0.26 * sky_state.w * smoothstep(0.91 - sky_state.z, 1.19 - sky_state.z, density);
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var gravel: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var ground_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var stone: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var litter: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var moss_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var turf_map: texture_2d<f32>;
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
 let lit=apply_pbr_lighting(pbr);
 // Apply gentle height-weighted aerial haze directly, bypassing
 // bevy_pbr::pbr_functions::apply_fog (broken on Adreno X1-45 Vulkan).
 // Delayed onset matches ridge.wgsl so mid-distance slopes stay green
 // behind unfogged StandardMaterial trees instead of washing out pale blue.
 let dist=max(length(p-view.world_position)-26.,0.);
 let h_falloff=exp(-max(p.y-2.,0.)*0.04);
 var f=fog;
 f.be.x=fog.be.x*(0.24+0.26*h_falloff);
 out.color=exponential_fog(f,lit,dist,vec3<f32>(0.));
 return out;
}
