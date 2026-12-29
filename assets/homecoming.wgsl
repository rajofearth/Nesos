#import bevy_pbr::{forward_io::VertexOutput,mesh_view_bindings::{view,globals}}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> sky: f32;

fn hash(p:vec2<f32>)->f32{
    let a=fract(vec3<f32>(p.xyx)*vec3<f32>(0.1031,0.1030,0.0973));
    let b=a+dot(a,a.yzx+33.33);
    return fract((b.x+b.y)*b.z);
}
fn noise(p:vec2<f32>)->f32{
    let i=floor(p);
    let f=fract(p);
    let u=f*f*(3.-2.*f);
    return mix(mix(hash(i),hash(i+vec2<f32>(1,0)),u.x),
               mix(hash(i+vec2<f32>(0,1)),hash(i+vec2<f32>(1,1)),u.x),u.y);
}
@fragment
fn fragment(in:VertexOutput)->@location(0) vec4<f32>{
    let p=in.world_position.xyz;
    let ray=normalize(p-view.world_position);
    let t=globals.time;
    let air=vec3<f32>(0.69,0.82,0.94);
    if sky>0.5{
        let q=ray.xz/(max(ray.y,0.)+0.08)*1.9+vec2<f32>(t*0.006,0.);
        let cloud=smoothstep(0.64,0.91,noise(q)*0.64+noise(q*2.9)*0.24+noise(q*7.)*0.12);
        let blue=mix(air,vec3<f32>(0.075,0.29,0.68),smoothstep(-0.08,0.68,ray.y));
        return vec4<f32>(mix(blue,vec3<f32>(1.0,0.98,0.91),cloud*0.85),1.);
    }
    let uv=p.xz*vec2<f32>(2.2,5.5);
    let a=noise(uv+vec2<f32>(t*0.45,t*0.72));
    let b=noise(uv.yx*1.8+vec2<f32>(-t*0.8,t*0.32));
    let c=noise(uv*4.2+vec2<f32>(t*0.52,-t));
    let ripples=0.49*a+0.31*b+0.2*c;
    let fresnel=pow(1.-abs(ray.y),4.);
    let harbor=smoothstep(-12.,5.,p.x)*smoothstep(-29.,-8.,p.z);
    let base=mix(vec3<f32>(0.009,0.125,0.25),vec3<f32>(0.009,0.36,0.36),harbor);
    let sea=mix(base*(0.46+1.22*ripples),air,0.48*fresnel*ripples);
    let glint=smoothstep(0.71,0.84,ripples)*(1.-smoothstep(22.,60.,distance(view.world_position,p)));
    let foam=(1.-smoothstep(0.,0.18,abs(p.x-5.)))*step(abs(p.z+3.),13.)*a;
    return vec4<f32>(mix(sea+glint+foam,air,0.55*smoothstep(80.,380.,distance(view.world_position,p))),1.);
}
