#import bevy_pbr::{mesh_functions,mesh_view_bindings::{globals,view},view_transformations::position_world_to_clip}
#ifdef PREPASS_PIPELINE
#import bevy_pbr::prepass_io::{Vertex,VertexOutput}
#else
#import bevy_pbr::forward_io::{Vertex,VertexOutput}
#endif
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var clouds: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var cloud_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var<uniform> sky_state: vec4<f32>;
fn shade(pos: vec3<f32>) -> f32 {
    let density = textureSampleLevel(clouds, cloud_sampler, pos.xz / 512.0 - sky_state.xy, 0.0).r;
    return 1.0 - 0.26 * sky_state.w * smoothstep(0.91 - sky_state.z, 1.19 - sky_state.z, density);
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> strength:f32;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<uniform> contact:vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var<uniform> weather:vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var<uniform> trail:array<vec4<f32>,4>;
@vertex
fn vertex(v:Vertex)->VertexOutput{
 var out:VertexOutput;
 let t=weather.w;
 var p=mesh_functions::mesh_position_local_to_world(mesh_functions::get_world_from_local(v.instance_index),vec4(v.position,1.)).xyz;
 let away=p.xz-view.world_position.xz;
 let dist=length(away);
 let dir=weather.xy;
 let phase=select(dot(p.xz,vec2(0.083,0.047)),v.color.x,strength<0.);
 let wave=phase-t*0.57;
 let gust=weather.z*(0.12+smoothstep(-0.3,1.2,sin(wave)+0.48*sin(wave*1.79+t*0.17)));
 if strength<0. {
 // Tree attributes are shared by bark and needles. Plain white atlas cards remain still.
 let weight=select(v.color.z,0.,all(v.color==vec4(1.)));
 let bend=weight*(0.105+0.044*sin(wave*2.2));
 let flutter=v.color.w*sqrt(weight)*0.032*sin(dot(p.xyz,vec3(0.8,1.4,0.3))-t*2.8);
 let sx=floor(v.color.y/256.);
 let slope=(vec2(sx,v.color.y-256.*sx)-128.)/127.;
 let exposure=clamp(1.+dot(slope,dir)*1.8,0.28,1.2);
 let sway=exposure*gust*(bend+flutter)*(1.-smoothstep(24.,64.,dist));
 p+=vec3(dir.x,0.,dir.y)*sway;
 }else{
 let travel=contact.zw;
 let axis=travel*inverseSqrt(max(0.001,dot(travel,travel)));
 let rel=p.xz-contact.xy;
 let along=dot(rel,axis);
 let side=rel-along*axis;
 let pressure=(1.-smoothstep(0.08,0.38,length(side)))*smoothstep(-0.96,-0.16,along)*(1.-smoothstep(0.,0.25,along));
 let push=(side*2.6+axis*0.22)*pressure*length(travel);
 // Add decaying wake from recent footsteps so bent blades recover smoothly after stopping.
 var wake=vec2(0.);
 for(var i=0;i<4;i++){
  let mark=trail[i];
  if mark.z>0.01 {
   let d=p.xz-mark.xy;
   let d2=dot(d,d);
   if d2<0.64 {
    let dir_t=vec2(cos(mark.w),sin(mark.w));
    let out_t=d*inverseSqrt(max(d2,0.002));
    let fall=(1.-smoothstep(0.06,0.80,sqrt(d2)))*mark.z;
    wake+=(out_t*0.85+dir_t*0.35)*fall*0.72;
   }
  }
 }
 let bend=v.uv.x*v.uv.x*abs(v.uv.y)*strength;
 let movement=1.-smoothstep(4.,12.,dist);
 let ripple=sin(dot(p.xz,vec2(0.81,0.48))-t*2.2);
 let delta=bend*(dir*(0.16+0.075*ripple)*gust*movement+(push*1.9+wake));
 // Alpha 0.25 marks opaque, coarse ground cover. Keep it outside the close view.
 let tuft=v.color.a<0.5;
 let coarse=max(1.-smoothstep(10.,26.,dist),smoothstep(69.,103.,dist));
 p.y-=select(smoothstep(38.,65.,dist),coarse,tuft)*(abs(v.uv.y)*v.uv.x+0.11);
 // Restore some projected width as a ribbon turns edge-on.
#ifdef VERTEX_NORMALS
 let facing = v.normal.xz;
#else
 let facing = vec2(0.);
#endif
 let eye = away * inverseSqrt(max(dot(away,away),0.0001));
 let alignment = dot(facing,eye)*inverseSqrt(max(dot(facing,facing),0.0001));
 let edge = (1.-abs(alignment))*smoothstep(0.01,0.04,dot(facing,facing));
 let offset = vec2(eye.y,-eye.x)*clamp(alignment*5.,-1.,1.)*sign(v.uv.y)*edge*0.005*(1.-v.uv.x*v.uv.x);
 p+=vec3(delta.x+offset.x,-length(delta)*0.25,delta.y+offset.y);
 }
 out.world_position=vec4(p,1.);
 out.position=position_world_to_clip(p);
#ifdef PREPASS_PIPELINE
#ifdef MOTION_VECTOR_PREPASS
 out.previous_world_position=out.world_position;
#endif
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
 out.unclipped_depth=out.position.z;
 out.position.z=min(1.,out.position.z);
#endif
#ifdef NORMAL_PREPASS_OR_DEFERRED_PREPASS
 out.world_normal=v.normal;
#endif
#else
 out.world_normal=select(normalize(mix(v.normal,vec3(0.,1.,0.),smoothstep(3.,22.,length(away))*0.85)),normalize(v.normal+vec3(0.,select(0.,0.21,v.color.w==0.),0.)),strength<0.);
#endif
 out.color=vec4(1.); if strength>0. {out.color=vec4(mix(v.color.rgb,vec3(0.046,0.072,0.024),smoothstep(8.,32.,dist)*0.32),v.color.a);}
#ifndef PREPASS_PIPELINE
 out.color=vec4(out.color.rgb*shade(p),out.color.a);
#endif
 out.uv=v.uv;
#ifdef VERTEX_TANGENTS
 out.world_tangent=v.tangent;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
 out.instance_index=v.instance_index;
#endif
#ifdef VISIBILITY_RANGE_DITHER
 out.visibility_range_dither=mesh_functions::get_visibility_range_dither_level(v.instance_index,mesh_functions::get_world_from_local(v.instance_index)[3]);
#endif
 return out;
}
