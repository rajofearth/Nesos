#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::{view,globals}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;
fn h(p:vec2<f32>)->f32{
 let a=fract(p.xyx*vec3(0.1031,0.103,0.0973));
 let b=a+dot(a,a.yzx+33.33);
 return fract((b.x+b.y)*b.z);
}
fn n(p:vec2<f32>)->f32{
 let i=floor(p);let f=fract(p);let u=f*f*(3.-2.*f);
 return mix(mix(h(i),h(i+vec2(1.,0.)),u.x),mix(h(i+vec2(0.,1.)),h(i+1.),u.x),u.y);
}
@fragment
fn fragment(in:VertexOutput)->@location(0) vec4<f32>{
 let d=normalize(in.world_position.xyz-view.world_position);
 let sun=max(dot(d,lighting.xyz),0.);
 let up=max(d.y,0.);
 let p=d.xz/(up+0.13)*2.2+view.world_position.xz*0.016-vec2(0.035,0.012)*globals.time;
 let f=n(p)*0.52+n(p*2.1)*0.26+n(p*4.3)*0.14+n(p*8.7)*0.08;
 let clouds=smoothstep(0.41,0.68,f)*smoothstep(0.,0.18,up);
 let blue=mix(vec3(0.62,0.75,0.86),vec3(0.042,0.18,0.42),sqrt(up));
 let sky=mix(blue,mix(vec3(1.1,1.06,1.),vec3(0.57,0.65,0.73),clouds),clouds);
 let dusk=1.-smoothstep(0.10,0.48,lighting.y);
 let tint=mix(sky,sky*vec3(0.76,0.53,0.52)+vec3(0.32,0.09,0.02)*pow(1.-up,4.),dusk);
 return vec4(mix(vec3(0.005,0.012,0.033)+vec3(0.7)*smoothstep(0.99965,0.9999,sun),tint+vec3(1.,0.77,0.44)*(0.12*pow(sun,12.)+0.62*pow(sun,220.)+9.*smoothstep(0.99988,0.99996,sun)),lighting.w),1.);
}
