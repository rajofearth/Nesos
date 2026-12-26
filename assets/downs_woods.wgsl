#import bevy_pbr::{forward_io::Vertex,mesh_functions,mesh_view_bindings::{view,globals},view_transformations::position_world_to_clip}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> sun: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var atlas: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var samp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var clouds: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var wood: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var birch_wood: texture_2d<f32>;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) p:vec3<f32>,
    @location(1) uv:vec2<f32>,
    @location(2) data:vec4<f32>,
    @location(3) axis:vec3<f32>,
    @location(4) next_view:vec4<f32>,
    @location(5) local_y:f32,
}

// Four azimuths per row pair (3 oaks + Silver Birch = 8 rows). Views on the reverse side share mirrored captures.
fn tile(sector:f32, kind:f32, uv:vec2<f32>)->vec2<f32>{
    let index=sector-4.*floor(sector/4.);
    let flip=fract(sector/8.)>=0.5;
    let coord=vec2(select(uv.x,1.-uv.x,flip),uv.y);
    return (coord+vec2(index%2.,floor(index/2.)+kind*2.))/vec2(2.,8.);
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
    let is_birch=kind>2.5;
    p+=vec3(tip.x,(seed-.5)*.55,tip.y)*crown*select(1.8,.82,is_birch);
    p.y+=(p.x-root.x)*(.5-seed)*select(.55,.26,is_birch)*crown;
    if !close {p.y-=smoothstep(130.,340.,dist)*.84;}
    let phase=dot(root.xz,vec2(.083,.047))-globals.time*.57;
    let sway=(sin(phase)+.28*sin(phase*2.3+local.y))*height*height*sky.w*select(1.,1.18,is_birch);
    p+=vec3(.13,0.,.05)*sway;
    if close && v.color.y>.5 {
        let flutter=sin(dot(p,vec3(2.4,2.9,1.4))-globals.time*3.8+phase);
        p+=vec3(.014,.009,.004)*flutter*sky.w*height*select(1.,1.35,is_birch);
    }
    let variation=fract(dot(root.xz,vec2(0.315,0.723)));
    o.data=vec4(v.color.xy,variation,select(dist,-max(.001,dist),close));
    o.axis=vec3(local.x,local.y-2.65,local.z);
    if close {o.axis=normalize((m*vec4(v.normal,0.)).xyz+vec3(.00001));}
    o.local_y=local.y;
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
    let is_birch=kind>2.5;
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
        // Keep billboard wood normals horizontal/cylindrical so lower birch trunks catch sun like close meshes.
        let axis_y=select(i.axis.y*0.18,i.axis.y,leaf>0.5);
        let depth_z=select(max((tex.b/tex.a-.38)*3.8,0.45),(tex.b/tex.a-.5)*5.,leaf>0.5);
        N=normalize(lateral*i.axis.x+vec3(0.,axis_y,0.)+V*depth_z);
    }
    if close && leaf>0.5 {
        // A gently curving rachis carries offset pairs of tapered leaflets.
        // Silver birch carries finer, airier paired diamond leaflets along slender twigs.
        let u=i.uv.x;
        let v=i.uv.y-select(.03,.045,is_birch)*sin(u*3.14159);
        let span=abs(v);
        let freq=select(3.6+.48*kind,5.4,is_birch);
        let side=fract((u-span*.38)*freq+select(.0,.2,v>.0));
        let blade=4.*side*(1.-side);
        let shape=min(u,.85*(1.-u))*select(1.72,1.42,is_birch);
        if span>select(.022,.018,is_birch) && (span>blade*shape+.025 || u>.988) {discard;}
        let vein=1.-smoothstep(.0,.08,abs(side-.5));
        tone*=(.73+.38*side+.14*vein+.055*sin(u*76.))*(.80+.20*u);
    }
    let hue=i.data.z;
    let dusk=1.-smoothstep(.09,.38,sun.y);
    let cd=textureSampleLevel(clouds,samp,fract(i.p.xz/520.-sky.xy),0.).r;
    let ndl=max(0.,(dot(N,sun.xyz)+.22*leaf)/(1.+.22*leaf));
    // Distant billboard birch trunks represent a full 3D white cylinder, so give gentle wrap light when backlit.
    let birch_trunk_wrap=select(0.,0.34,!close && is_birch && leaf<0.5);
    let lit=(1.-.34*smoothstep(.84-sky.z,1.12-sky.z,cd))*max(ndl,birch_trunk_wrap);
    let summer=mix(vec3(.037,.076,.030),vec3(.105,.139,.044),hue*hue);
    let oak_tint=summer*select(select(vec3(1.),vec3(.75,.86,1.11),kind>.5),vec3(1.18,1.12,.88),kind>1.5);
    let birch_tint=mix(vec3(.095,.164,.038),vec3(.168,.208,.052),hue);
    let tint=select(oak_tint,birch_tint,is_birch);
    let base_fissure=smoothstep(0.04,0.40,i.local_y);
    var bark=select(vec3(.083,.065,.045),mix(vec3(.20,.19,.17),vec3(.68,.66,.60),base_fissure),is_birch);
    if close && leaf<.5 {
        // Blend both vertical bark projections on the curved trunk. Gradual
        // mixing avoids seams and keeps texture scale consistent across trees.
        let w=N.x*N.x;
        let uv_scale=select(vec2(.73,.48),vec2(.95,.62),is_birch);
        let uv_x=fract(i.p.zy*uv_scale);
        let uv_z=fract(i.p.xy*uv_scale);
        let t_w=w/max(.001,w+N.z*N.z);
        if is_birch {
            let bx=textureSampleLevel(birch_wood,samp,uv_x,0.).rgb;
            let bz=textureSampleLevel(birch_wood,samp,uv_z,0.).rgb;
            let papery=mix(bz,bx,t_w)*0.90;
            // Mature silver birch trunks darken with rough fissures right near the root collar.
            bark=mix(papery*vec3(.24,.22,.19),papery,base_fissure);
            tone=.76+.12*N.y;
        } else {
            let x=textureSampleLevel(wood,samp,uv_x,0.).rgb;
            let z=textureSampleLevel(wood,samp,uv_z,0.).rgb;
            bark=mix(z,x,t_w)*1.3;
            tone=.72+.12*N.y;
        }
    }
    let N_sky=normalize(mix(N,vec3(N.x*.6,max(N.y,.18),N.z*.6),leaf*.6));
    let day_ir=vec3(.209424,.260891,.367083)+vec3(.067170,.088842,.120590)*N_sky.x+vec3(.211683,.262582,.372720)*N_sky.y+vec3(-.059156,-.080388,-.113399)*N_sky.z;
    let dusk_ir=vec3(.309567,.311636,.320766)+vec3(.064866,.052850,.036904)*N_sky.x+vec3(.255104,.272551,.301435)*N_sky.y+vec3(-.126480,-.096465,-.059008)*N_sky.z;
    let sky_fill=max(mix(day_ir,dusk_ir,dusk),vec3(.08+.08*leaf));
    let direct=mix(vec3(1.68,1.5,1.18),vec3(2.08,.95,.39),dusk);
    let back=max(dot(-V,sun.xyz),0.);
    let transmitted=leaf*(.03+.24*back*sqrt(back))*(.3+.7*max(-dot(N,sun.xyz),0.))*select(1.,1.42,is_birch);
    let light=sky_fill*mix(1.12,1.42,leaf)+direct*(lit+transmitted);
    let col=mix(bark,tint,leaf)*light*(.36+tone*1.00);
    let fog=mix(vec3(.54,.61,.70),vec3(.84,.59,.42),dusk);
    return vec4(mix(col,fog,1.-exp(-max(dist-31.,0.)*.00138)),1.);
}
