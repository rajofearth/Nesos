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
    @location(4) next_view:vec4<f32>,
}

// Four azimuths per row pair. Views on the reverse side share mirrored captures.
fn tile(sector:f32, kind:f32, uv:vec2<f32>)->vec2<f32>{
    let index=sector-4.*floor(sector/4.);
    let flip=fract(sector/8.)>=0.5;
    let coord=vec2(select(uv.x,1.-uv.x,flip),uv.y);
    return (coord+vec2(index%2.,floor(index/2.)+kind*2.))/vec2(2.,6.);
}

@vertex
fn vertex(v:Vertex)->Out {
    var o:Out;
    let m=mesh_functions::get_world_from_local(v.instance_index);
    let close=v.color.w>0.5;
    let kind=select(-v.color.w,v.color.w-1.,close);
    let root=select(v.position,m[3].xyz,close);
    let to_eye=view.world_position.xz-root.xz;
    let dist=length(to_eye);
    var p=mesh_functions::mesh_position_local_to_world(m,vec4(v.position,1.)).xyz;
    var local=v.position;
    o.next_view=vec4(0.,0.,0.,kind);
    o.uv=v.uv;
    if !close {
        let right=vec2(to_eye.y,-to_eye.x)/max(dist,0.01);
        let azimuth=(atan2(right.y,right.x)+v.color.y)*1.273239545;
        let sector=floor(azimuth);
        o.uv=tile(sector,kind,v.uv);
        o.next_view=vec4(tile(sector+1.,kind,v.uv),smoothstep(.12,.88,fract(azimuth)),kind);
        local=vec3((v.uv.x-0.5)*5.333,4.86-v.uv.y*5.12,0.);
        p=root+vec3(right.x*local.x*v.color.z,local.y,right.y*local.x*v.color.z)*v.color.x;
    }
    let height=clamp(local.y*0.22,0.,1.);
    let seed=fract(dot(root.xz,vec2(.167,.351)));
    let crown=smoothstep(.16,.96,height);
    let tip=vec2(seed-.5,fract(seed*7.3)-.5);
    p+=vec3(tip.x,(seed-.5)*.55,tip.y)*crown*1.8;
    p.y+=(p.x-root.x)*(.5-seed)*.55*crown;
    if !close {p.y-=smoothstep(130.,340.,dist)*.84;}
    let phase=dot(root.xz,vec2(.083,.047))-globals.time*.57;
    let sway=(sin(phase)+.28*sin(phase*2.3+local.y))*height*height*sky.w;
    p+=vec3(.13,0.,.05)*sway;
    if close && v.color.y>.5 {
        let flutter=sin(dot(p,vec3(2.4,2.9,1.4))-globals.time*3.8+phase);
        p+=vec3(.014,.009,.004)*flutter*sky.w*height;
    }
    let variation=fract(dot(root.xz,vec2(0.315,0.723)));
    o.data=vec4(v.color.xy,variation,select(dist,-max(.001,dist),close));
    o.axis=vec3(local.x,local.y-2.65,local.z);
    if close {o.axis=normalize((m*vec4(v.normal,0.)).xyz+vec3(.00001));}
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
    let kind=i.next_view.w;
    if !close {
        // Blend both leaf coverage and projected depth so the image doesn't
        // switch abruptly at the boundary between two viewing directions.
        let a=textureSampleLevel(atlas,samp,i.uv,0.);
        let b=textureSampleLevel(atlas,samp,i.next_view.xy,0.);
        let tex=mix(a,b,i.next_view.z);
        if tex.a<.19+.33*px {discard;}
        tone=tex.r/tex.a;
        leaf=tex.g/tex.a;
        let lateral=normalize(vec3(V.z,0.,-V.x));
        N=normalize(lateral*i.axis.x+vec3(0.,i.axis.y,0.)+V*(tex.b/tex.a-.5)*5.);
    }
    if close && leaf>0.5 {
        // A gently curving rachis carries offset pairs of tapered leaflets.
        let u=i.uv.x;
        let v=i.uv.y-.03*sin(u*3.14159);
        let span=abs(v);
        let side=fract((u-span*.38)*(3.6+.48*kind)+select(.0,.2,v>.0));
        let blade=4.*side*(1.-side);
        let shape=min(u,.85*(1.-u))*1.72;
        if span>.022 && (span>blade*shape+.025 || u>.988) {discard;}
        let vein=1.-smoothstep(.0,.08,abs(side-.5));
        tone*=(.73+.38*side+.14*vein+.055*sin(u*76.))*(.80+.20*u);
    }
    let hue=i.data.z;
    let dusk=1.-smoothstep(.09,.38,sun.y);
    let cd=textureSampleLevel(clouds,samp,fract(i.p.xz/520.-sky.xy),0.).r;
    let ndl=max(0.,(dot(N,sun.xyz)+.22*leaf)/(1.+.22*leaf));
    let lit=(1.-.34*smoothstep(.84-sky.z,1.12-sky.z,cd))*ndl;
    let summer=mix(vec3(.037,.076,.030),vec3(.105,.139,.044),hue*hue);
    let tint=summer*select(select(vec3(1.),vec3(.75,.86,1.11),kind>.5),vec3(1.18,1.12,.88),kind>1.5);
    var bark=vec3(.083,.065,.045);
    if close && leaf<.5 {
        // Blend both vertical bark projections on the curved trunk. Gradual
        // mixing avoids seams and keeps texture scale consistent across trees.
        let w=N.x*N.x;
        let x=textureSampleLevel(wood,samp,fract(i.p.zy*vec2(.73,.48)),0.).rgb;
        let z=textureSampleLevel(wood,samp,fract(i.p.xy*vec2(.73,.48)),0.).rgb;
        bark=mix(z,x,w/max(.001,w+N.z*N.z))*1.3;
        tone=.72+.12*N.y;
    }
    let N_sky=normalize(mix(N,vec3(N.x*.6,max(N.y,.18),N.z*.6),leaf*.6));
    let day_ir=vec3(.209424,.260891,.367083)+vec3(.067170,.088842,.120590)*N_sky.x+vec3(.211683,.262582,.372720)*N_sky.y+vec3(-.059156,-.080388,-.113399)*N_sky.z;
    let dusk_ir=vec3(.309567,.311636,.320766)+vec3(.064866,.052850,.036904)*N_sky.x+vec3(.255104,.272551,.301435)*N_sky.y+vec3(-.126480,-.096465,-.059008)*N_sky.z;
    let sky_fill=max(mix(day_ir,dusk_ir,dusk),vec3(.08+.08*leaf));
    let direct=mix(vec3(1.68,1.5,1.18),vec3(2.08,.95,.39),dusk);
    let back=max(dot(-V,sun.xyz),0.);
    let transmitted=leaf*(.03+.24*back*sqrt(back))*(.3+.7*max(-dot(N,sun.xyz),0.));
    let light=sky_fill*mix(1.12,1.42,leaf)+direct*(lit+transmitted);
    let col=mix(bark,tint,leaf)*light*(.36+tone*1.00);
    let fog=mix(vec3(.54,.61,.70),vec3(.84,.59,.42),dusk);
    return vec4(mix(col,fog,1.-exp(-max(dist-31.,0.)*.00138)),1.);
}
