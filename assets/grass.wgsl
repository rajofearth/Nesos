#import bevy_pbr::{forward_io::{Vertex,VertexOutput},mesh_view_bindings::{globals,view},view_transformations::position_world_to_clip}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> strength:f32;
@vertex
fn vertex(v:Vertex)->VertexOutput{
 var out:VertexOutput;
 let t=globals.time;
 var p=v.position;
 let gust=sin(dot(p.xz,vec2(0.81,0.48))-t*1.9)+0.46*sin(dot(p.xz,vec2(2.9,-1.2))-t*3.1);
 let away=p.xz-view.world_position.xz;
 let push=away*(1.-smoothstep(0.08,0.81,length(away)));
 let bend=v.uv.x*v.uv.x*v.uv.y*strength;
 let delta=bend*(vec2(0.13,0.044)*gust+push*1.9);
 p+=vec3(delta.x,-length(delta)*0.25,delta.y);
 out.world_position=vec4(p,1.);
 out.position=position_world_to_clip(p);
 out.world_normal=v.normal;
 out.color=v.color;
 out.uv=v.uv;
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
 out.instance_index=v.instance_index;
#endif
 return out;
}
