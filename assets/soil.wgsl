#import bevy_pbr::{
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
@fragment
fn fragment(in:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
 var pbr=pbr_input_from_standard_material(in,front);
 let p=in.world_position.xyz;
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
 let surface=mix(mix(meadow,bank*0.53,wet),mix(rock*0.59,moss*0.72,in.color.b),slope);
 pbr.material.base_color=vec4(surface*(1.-0.43*wet),1.);
 pbr.material.perceptual_roughness=0.96-0.42*wet;
 var out:FragmentOutput;
 out.color=main_pass_post_lighting_processing(pbr,apply_pbr_lighting(pbr));
 return out;
}
