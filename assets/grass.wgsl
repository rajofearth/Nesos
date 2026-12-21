#import bevy_pbr::{mesh_functions,forward_io::{Vertex,VertexOutput},mesh_view_bindings::{globals,view},view_transformations::position_world_to_clip}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> strength:f32;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<uniform> contact:vec2<f32>;
@vertex
fn vertex(v:Vertex)->VertexOutput{
 var out:VertexOutput;
 let t=globals.time;
 var p=mesh_functions::mesh_position_local_to_world(mesh_functions::get_world_from_local(v.instance_index),vec4(v.position,1.)).xyz;
 let gust=sin(dot(p.xz,vec2(0.81,0.48))-t*1.9)+0.46*sin(dot(p.xz,vec2(2.9,-1.2))-t*3.1);
 let away=p.xz-view.world_position.xz;
 let separation=p.xz-contact; let push=separation*(1.-smoothstep(0.08,0.92,length(separation)));
 let bend=v.uv.x*v.uv.x*abs(v.uv.y)*strength;
 let dist=length(away); let movement=1.-smoothstep(4.,12.,dist);
 let delta=bend*(vec2(0.085,0.035)*gust*movement+push*1.9);
 if strength<0. {
 let crown=smoothstep(1.5,19.,p.y);
 let sway=sin(t*1.36-dot(p.xz,vec2(0.17,0.09)))*0.23+gust*0.067;
 p+=vec3(sway,gust*0.026,sway*0.44)*crown*(1.-smoothstep(15.,52.,dist));
 }else{
 // Alpha 0.25 marks opaque, coarse ground cover. Keep it outside the close view.
 let tuft=v.color.a<0.5;
 let coarse=max(1.-smoothstep(10.,26.,dist),smoothstep(69.,103.,dist));
 p.y-=select(smoothstep(38.,65.,dist),coarse,tuft)*(abs(v.uv.y)*v.uv.x+0.11);
 // Restore some projected width as a ribbon turns edge-on.
 let facing = v.normal.xz;
 let eye = away * inverseSqrt(max(dot(away,away),0.0001));
 let alignment = dot(facing,eye)*inverseSqrt(max(dot(facing,facing),0.0001));
 let edge = (1.-abs(alignment))*smoothstep(0.01,0.04,dot(facing,facing));
 let offset = vec2(eye.y,-eye.x)*clamp(alignment*5.,-1.,1.)*sign(v.uv.y)*edge*0.005*(1.-v.uv.x*v.uv.x);
 p+=vec3(delta.x+offset.x,-length(delta)*0.25,delta.y+offset.y);
 }
 out.world_position=vec4(p,1.);
 out.position=position_world_to_clip(p);
 out.world_normal=select(normalize(mix(v.normal,vec3(0.,1.,0.),smoothstep(3.,22.,length(away))*0.85)),v.normal,strength<0.);
 out.color=v.color; if strength>0. {out.color=vec4(mix(v.color.rgb,vec3(0.046,0.072,0.024),smoothstep(8.,32.,dist)*0.32),v.color.a);}
 out.uv=v.uv;
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
 out.instance_index=v.instance_index;
#endif
#ifdef VISIBILITY_RANGE_DITHER
 out.visibility_range_dither=mesh_functions::get_visibility_range_dither_level(v.instance_index,mesh_functions::get_world_from_local(v.instance_index)[3]);
#endif
 return out;
}
