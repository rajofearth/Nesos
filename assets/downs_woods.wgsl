#import bevy_pbr::{forward_io::Vertex,mesh_functions,mesh_view_bindings::{view,globals},view_transformations::position_world_to_clip}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> sun: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var atlas: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var samp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var clouds: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var wood: texture_2d<f32>;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) p:vec3<f32>,
    @location(1) uv:vec2<f32>,
    @location(2) data:vec4<f32>,
    @location(3) axis:vec3<f32>,
}

@vertex
fn vertex(v:Vertex)->Out {
    var o:Out;
    let m=mesh_functions::get_world_from_local(v.instance_index);
    let close=v.color.w>0.5;
    let root=select(v.position,m[3].xyz,close);
    let to_eye=view.world_position.xz-root.xz;
    let dist=length(to_eye);
    let right=vec2(to_eye.y,-to_eye.x)/max(dist,0.01);
    let angle=atan2(right.y,right.x)+v.color.y;
    let sector=floor(angle*1.27324+0.5);
    let index=sector-4.*floor(sector/4.);
    let flip=fract(sector/8.)>=0.5;
    let uv=vec2(select(v.uv.x,1.-v.uv.x,flip),v.uv.y);
    o.uv=select((uv+vec2(index%2.,floor(index/2.)))*0.5,v.uv,close);
    var p=mesh_functions::mesh_position_local_to_world(m,vec4(v.position,1.)).xyz;
    var local=v.position;
    if !close {
        local=vec3((v.uv.x-0.5)*5.333,4.86-v.uv.y*5.12,0.);
        p=root+vec3(right.x*local.x*v.color.z,local.y,right.y*local.x*v.color.z)*v.color.x;
    }
    let height=clamp(local.y*0.22,0.,1.);
    // Vary the crown lean and branching height in both representations.
    let seed=fract(dot(root.xz,vec2(.167,.351)));
    let crown=smoothstep(.16,.96,height);
    let tip=vec2(seed-.5,fract(seed*7.3)-.5);
    p+=vec3(tip.x,(seed-.5)*.55,tip.y)*crown*1.8;
    p.y+=(p.x-root.x)*(.5-seed)*.55*crown;
    if !close {p.y-=smoothstep(130.,340.,dist)*.84;}
    let phase=dot(root.xz,vec2(.083,.047))-globals.time*.57;
    let sway=(sin(phase)+.28*sin(phase*2.3+local.y))*height*height*sky.w;
    p+=vec3(.13,0.,.05)*sway;
    let variation=fract(dot(root.xz,vec2(0.315,0.723)));
    o.data=vec4(v.color.xy,variation,select(dist,-dist,close));
    o.axis=vec3(local.x,local.y-2.65,local.z);
    if close {o.axis=(m*vec4(o.axis,0.)).xyz;}
    o.p=p;
    o.clip=position_world_to_clip(p);
    if (!close && (dist<16. || dist>435.)) || (close && dist>21.) {o.clip=vec4(0.,0.,-1.,1.);}
    return o;
}
@fragment
fn fragment(i:Out)->@location(0) vec4<f32>{
    let dist=abs(i.data.w);
    let close=i.data.w<0.;
    let px=fract(52.982*fract(dot(i.clip.xy,vec2(.06711056,.00583715))));
    if (smoothstep(16.,21.,dist)>px)==close || px<smoothstep(365.,435.,dist) {discard;}
    var tone=i.data.x;
    var leaf=i.data.y;
    var N=normalize(i.axis+vec3(.001));
    let V=normalize(view.world_position-i.p);
    if !close {
        let tex=textureSampleLevel(atlas,samp,i.uv,0.);
        if tex.a<.38 {discard;}
        tone=tex.r/tex.a;
        leaf=tex.g/tex.a;
        let lateral=normalize(vec3(V.z,0.,-V.x));
        N=normalize(lateral*i.axis.x+vec3(0.,i.axis.y,0.)+V*(tex.b/tex.a-.5)*5.);
    }
    if close && leaf>0.5 {
        // Paired leaflets branch away from a central vein on each spray.
        let u=i.uv.x;
        let v=abs(i.uv.y);
        let rachis=u-v*.38;
        let side=fract(rachis*3.8);
        let w=(1.-abs(2.*side-1.))*min(u,1.-u)*1.6;
        if v>0.032 && (v>w+.035 || u>.975) {discard;}
        tone*=.80+.26*side+.10*sin(u*76.);
    }
    let hue=i.data.z;
    let dusk=1.-smoothstep(.09,.38,sun.y);
    let cd=textureSampleLevel(clouds,samp,fract(i.p.xz/520.-sky.xy),0.).r;
    let lit=(1.-.34*smoothstep(.84-sky.z,1.12-sky.z,cd))*max(0.,dot(N,sun.xyz));
    let tint=mix(vec3(.034,.070,.032),vec3(.095,.121,.040),hue*hue);
    var bark=vec3(.083,.065,.045);
    if close && leaf<.5 {
        let tc=vec2(i.p.x*.54+i.p.z*.4,i.p.y*.38);
        bark=textureSampleLevel(wood,samp,fract(tc),0.).rgb*1.55;
        tone=.78;
    }
    let sky_fill=mix(vec3(.23,.31,.43),vec3(.56,.62,.71),N.y*.5+.5);
    let direct=mix(vec3(1.68,1.5,1.18),vec3(2.08,.95,.39),dusk);
    let light=sky_fill*1.14+direct*(lit+.16*leaf*max(dot(-V,sun.xyz),0.));
    let col=mix(bark,tint,leaf)*light*(.28+tone*1.12);
    let fog=mix(vec3(.54,.67,.82),vec3(.79,.54,.36),dusk);
    return vec4(mix(col,fog,1.-exp(-max(dist-31.,0.)*.00138)),1.);
}
