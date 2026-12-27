#import "downs_grass.wgsl"::local_wind_gust
#import "downs_sky.wgsl"::{cloud_plane, valley_air}
#import bevy_pbr::{forward_io::Vertex,mesh_functions,mesh_view_bindings::{view,globals},view_transformations::position_world_to_clip}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> sun: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var atlas: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var samp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var clouds: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var wood: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var birch_wood: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var alder_wood: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var maple_wood: texture_2d<f32>;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) p:vec3<f32>,
    @location(1) uv:vec2<f32>,
    @location(2) data:vec4<f32>,
    @location(3) axis:vec3<f32>,
    @location(4) next_view:vec4<f32>,
    @location(5) local_y:f32,
}

// Four azimuths per row pair (3 oaks + Silver Birch + Alder + Woodland Maple = 12 rows).
// Views on the reverse side share mirrored captures.
fn tile(sector:f32, kind:f32, uv:vec2<f32>)->vec2<f32>{
    let index=sector-4.*floor(sector/4.);
    let flip=fract(sector/8.)>=0.5;
    let coord=vec2(select(uv.x,1.-uv.x,flip),uv.y);
    return (coord+vec2(index%2.,floor(index/2.)+kind*2.))/vec2(2.,12.);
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
    let is_birch=kind>2.5 && kind<3.5;
    let is_alder=kind>3.5 && kind<4.5;
    let is_maple=kind>4.5;
    let bend_amt=select(select(select(1.8,.82,is_birch),.95,is_alder),1.10,is_maple);
    let tilt_amt=select(select(select(.55,.26,is_birch),.30,is_alder),.34,is_maple);
    let sway_mul=select(select(select(0.86,1.38,is_birch),.92,is_alder),1.06,is_maple);
    let flutter_mul=select(select(select(1.,1.35,is_birch),1.05,is_alder),1.18,is_maple);
    p+=vec3(tip.x,(seed-.5)*.55,tip.y)*crown*bend_amt;
    p.y+=(p.x-root.x)*(.5-seed)*tilt_amt*crown;
    if !close {p.y-=smoothstep(130.,340.,dist)*.84;}
    // No local wind texture on this material. Reconstruct wind.rs's
    // prevailing direction, then use exactly the meadow's travelling waves.
    let time=globals.time;
    let angle=.56+.24*sin(time*.045);
    let dir=vec2(cos(angle),sin(angle));
    let crosswind=vec2(-dir.y,dir.x);
    let strength=min(sky.w,1.8);
    let gust=local_wind_gust(root.xz,time,dir*strength,.42);
    let pressure=dot(dir,gust);
    // Heavy trunk and primary boughs: unhurried rolling sway in calm air, strong lean in storms.
    let phase=dot(root.xz,dir)*.078-time*.56+seed*1.4;
    let sway=dir*(.072+.068*sin(phase))+.058*gust;
    let lean=sway*strength*height*height*sway_mul;
    p+=vec3(lean.x,-dot(lean,lean)*.04,lean.y);
    if close {
        // Radial torsion peaks at outer branches, fading at the card handoff.
        let arm=p.xz-root.xz;
        let reach=saturate(length(local.xz)*.53)*crown*(1.-smoothstep(16.,21.,dist));
        let branch=sin(dot(arm,vec2(1.05,.65))+local.y*1.45-time*1.25+seed*6.28);
        let flex=reach*strength*(.46+.44*pressure)*sway_mul;
        let twist=vec2(-arm.y,arm.x)*(.011*branch*flex);
        p+=vec3(twist.x,.042*branch*flex,twist.y);
        if v.color.y>.5 {
            // Anchor spray bases. The outer edge flexes faster than the rib.
            let edge=saturate(v.uv.x+.8*abs(v.uv.y));
            let ripple=sin(dot(p,vec3(2.8,4.1,2.5))-time*4.8+phase);
            let flutter=ripple*edge*flutter_mul*strength*height*(.008+.009*pressure);
            p+=vec3(crosswind.x,.74,crosswind.y)*flutter;
        }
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
    var coverage=1.;
    var N=normalize(i.axis+vec3(.001));
    let V=normalize(view.world_position-i.p);
    let kind=i.next_view.w;
    let is_birch=kind>2.5 && kind<3.5;
    let is_alder=kind>3.5 && kind<4.5;
    let is_maple=kind>4.5;
    if !close {
        // Blend both leaf coverage and projected depth so the image doesn't
        // switch abruptly at the boundary between two viewing directions.
        let a=textureSampleLevel(atlas,samp,i.uv,0.);
        let b=textureSampleLevel(atlas,samp,i.next_view.xy,0.);
        let tex=mix(a,b,i.next_view.z);
#ifdef MULTISAMPLED
        // Keep the old cutoff midpoint, spreading partial atlas edges across samples.
        coverage=smoothstep(.12,.62,tex.a);
        if coverage<=0. {discard;}
#else
        if tex.a<.28+.18*px {discard;}
#endif
        tone=tex.r/tex.a;
        leaf=tex.g/tex.a;
        let lateral=normalize(vec3(V.z,0.,-V.x));
        // Keep billboard wood normals horizontal/cylindrical so lower trunks catch sun like close meshes.
        let axis_y=select(i.axis.y*0.18,i.axis.y,leaf>0.5);
        let depth_z=select(max((tex.b/tex.a-.38)*3.8,0.45),(tex.b/tex.a-.5)*5.,leaf>0.5);
        N=normalize(lateral*i.axis.x+vec3(0.,axis_y,0.)+V*depth_z);
    }
    var leaf_vein=0.;
    var leaf_edge=0.;
    if close && leaf>0.5 {
        // Species-specific foliage silhouettes along each spray:
        // oaks = offset oak leaflets, birch = airy paired diamond leaflets,
        // alder = dense serrated ovate leaves, maple = broader palmately-lobed clusters.
        let u=i.uv.x;
        let curve=select(select(select(.03,.045,is_birch),.025,is_alder),.030,is_maple);
        let v=i.uv.y-curve*sin(u*3.14159);
        let span=abs(v);
        let freq=select(select(select(3.6+.48*kind,5.4,is_birch),4.8,is_alder),4.2,is_maple);
        let side=fract((u-span*.38)*freq+select(.0,.2,v>.0));
        var blade=4.*side*(1.-side);
        if is_alder {
            blade*=0.90+0.12*abs(sin(side*18.85));
        } else if is_maple {
            blade*=0.76+0.30*abs(sin(side*9.42));
        }
        let shape_mul=select(select(select(1.72,1.42,is_birch),1.62,is_alder),1.54,is_maple);
        let shape=min(u,.85*(1.-u))*shape_mul;
        let stem=select(select(.022,.018,is_birch),.020,is_alder);
#ifdef MULTISAMPLED
        let edge=max(stem-span,min(blade*shape+.025-span,.988-u));
        coverage=clamp(.5+edge/max(fwidth(edge),.001),0.,1.);
        if coverage<=0. {discard;}
#else
        if span>stem && (span>blade*shape+.025 || u>.988) {discard;}
#endif
        leaf_vein=1.-smoothstep(.0,.08,abs(side-.5));
        leaf_edge=clamp(span/max(blade*shape+.025,.02),0.,1.);
        // Tilt leaf normal gently across each leaflet blade for crisp specular glints (kills flat painted look).
        let cup_tilt=(side-.5)*.46+select(-.18,.18,v>.0)*leaf_edge;
        let side_t=normalize(cross(N,vec3(0.,1.,0.001))+vec3(.001));
        N=normalize(N+side_t*cup_tilt+vec3(0.,leaf_vein*.14,0.));
        tone*=(.68+.42*side+.16*leaf_vein+.055*sin(u*76.))*(.76+.24*u);
    }
    let hue=i.data.z;
    let day=clamp(sun.w,0.,1.);
    let dusk=(1.-smoothstep(.09,.38,sun.y))*day;
    let overcast=smoothstep(.56,.92,sky.z);
    let wet=smoothstep(.72,.96,sky.z);
    let sun_dir=normalize(sun.xyz);
    let cd=textureSampleLevel(clouds,samp,fract(cloud_plane(i.p,sun_dir)-sky.xy),0.).r;
    let summer=mix(vec3(.037,.076,.030),vec3(.093,.139,.051),hue*hue);
    let oak_tint=summer*select(select(vec3(1.),vec3(.75,.86,1.11),kind>.5),vec3(1.13,1.10,.94),kind>1.5);
    let birch_tint=mix(vec3(.071,.149,.047),vec3(.132,.193,.065),hue);
    let alder_tint=mix(vec3(.024,.066,.026),vec3(.054,.110,.036),hue);
    let maple_base=mix(vec3(.076,.122,.028),vec3(.182,.144,.034),hue);
    let maple_crown_warm=smoothstep(1.8,4.3,i.local_y)*0.42;
    let maple_tint=mix(maple_base,maple_base*vec3(1.16,0.97,0.82),maple_crown_warm);
    let tint=select(select(select(oak_tint,birch_tint,is_birch),alder_tint,is_alder),maple_tint,is_maple);
    let base_fissure=smoothstep(0.04,0.40,i.local_y);
    // Distant bark albedos calibrated to each species' close-up bark texture linear mean for seamless 16-21m fade.
    let birch_far_bark=mix(vec3(.20,.19,.17),vec3(.68,.66,.60),base_fissure);
    let alder_far_bark=vec3(.055,.051,.015);
    let maple_far_bark=vec3(.216,.189,.107);
    var bark=select(select(select(vec3(.083,.065,.045),birch_far_bark,is_birch),alder_far_bark,is_alder),maple_far_bark,is_maple);
    if close && leaf<.5 {
        // Blend both vertical bark projections on the curved trunk. Gradual
        // mixing avoids seams and keeps texture scale consistent across trees.
        let w=N.x*N.x;
        let uv_scale=select(select(select(vec2(.73,.48),vec2(.95,.62),is_birch),vec2(.86,.56),is_alder),vec2(.82,.54),is_maple);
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
        } else if is_alder {
            let ax=textureSampleLevel(alder_wood,samp,uv_x,0.).rgb;
            let az=textureSampleLevel(alder_wood,samp,uv_z,0.).rgb;
            bark=mix(az,ax,t_w)*1.45;
            tone=.70+.12*N.y;
        } else if is_maple {
            let mx=textureSampleLevel(maple_wood,samp,uv_x,0.).rgb;
            let mz=textureSampleLevel(maple_wood,samp,uv_z,0.).rgb;
            bark=mix(mz,mx,t_w)*0.72;
            tone=.74+.12*N.y;
        } else {
            let x=textureSampleLevel(wood,samp,uv_x,0.).rgb;
            let z=textureSampleLevel(wood,samp,uv_z,0.).rgb;
            bark=mix(z,x,t_w)*1.3;
            tone=.72+.12*N.y;
        }
        // Screen-space micro-relief bump from bark luminance gradients (0 extra texture fetches!)
        let b_lum=dot(bark,vec3(.3,.59,.11));
        let dpx=dpdx(i.p);
        let dpy=dpdy(i.p);
        let grad=dpx*dpdx(b_lum)+dpy*dpdy(b_lum);
        let gl=length(grad);
        if gl>1e-5 {
            N=normalize(N-(grad/gl)*min(gl*18.,.36));
        }
        // Crevice self-darkening in bark furrows
        tone*=.82+.32*clamp(b_lum*2.2,0.,1.);
    }
    let ndl=max(0.,(dot(N,sun_dir)+.16*leaf)/(1.+.16*leaf));
    // Distant billboard trunks represent full 3D cylinders; gentle wrap light avoids dark backlit snap across 16-21m.
    let trunk_wrap_amt=select(select(select(0.,0.34,is_birch),0.08,is_alder),0.14,is_maple);
    let trunk_wrap=select(0.,trunk_wrap_amt,!close && leaf<0.5);
    let cloud_sh=1.-.42*day*smoothstep(.84-sky.z,1.12-sky.z,cd);
    let lit=cloud_sh*(1.-.45*overcast)*max(ndl,trunk_wrap);
    let N_sky=normalize(mix(N,vec3(N.x*.6,max(N.y,.18),N.z*.6),leaf*.55));
    let day_ir=vec3(.209424,.260891,.367083)+vec3(.067170,.088842,.120590)*N_sky.x+vec3(.211683,.262582,.372720)*N_sky.y+vec3(-.059156,-.080388,-.113399)*N_sky.z;
    let dusk_ir=vec3(.309567,.311636,.320766)+vec3(.064866,.052850,.036904)*N_sky.x+vec3(.255104,.272551,.301435)*N_sky.y+vec3(-.126480,-.096465,-.059008)*N_sky.z;
    let night_ir=vec3(.024,.038,.066)+vec3(.014,.022,.040)*max(N_sky.y,0.);
    let day_fill=max(mix(day_ir,dusk_ir,dusk),vec3(.06+.06*leaf))*mix(vec3(1.),vec3(.78,.82,.87),overcast*.55);
    let sky_fill=mix(night_ir,day_fill,day);
    let direct=mix(vec3(.15,.22,.38),mix(vec3(1.74,1.54,1.20),vec3(2.12,.96,.40),dusk),day);
    let back=max(dot(-V,sun_dir),0.);
    let trans_mul=select(select(select(1.,1.24,is_birch),0.88,is_alder),1.28,is_maple);
    let transmitted=leaf*(.03+.28*back*sqrt(back))*(.28+.72*max(-dot(N,sun_dir),0.))*trans_mul*day*(1.-.55*overcast);
    // Waxy cuticle specular on leaves + wet rain sheen on bark/foliage (Tokuyoshi-Kaplanyan clamped highlight)
    let H=normalize(sun_dir+V);
    let ndh=max(dot(N,H),0.);
    let fres=pow(1.-clamp(dot(N,V),0.,1.),4.);
    let spec_pow=mix(mix(12.,22.,leaf),36.,wet);
    let spec_str=(leaf*.16+wet*(.14+.16*leaf))*(.45+.55*fres);
    let spec=pow(ndh,spec_pow)*spec_str*cloud_sh*(1.-.4*overcast);
    let sky_glint=fres*sky_fill*(leaf*.14+wet*.24)*smoothstep(-.1,.7,N.y);
    // Porous rain darkening + grounded damp-moss root collar on lower trunks (shared by meshes & cards)
    let collar_moss=(1.-smoothstep(.02,.32,i.local_y))*(1.-leaf);
    let wet_bark=mix(bark,bark*vec3(.56,.64,.42),collar_moss*.52)*mix(1.,.58,wet);
    let wet_leaf=tint*mix(1.,.82,wet);
    let albedo=mix(wet_bark,wet_leaf,leaf);
    // Grounded tree root-collar & lower-trunk contact shadow + canopy bowl AO (seamless across 16-21 m)
    let root_tight=smoothstep(.00,.38,i.local_y);
    let root_broad=smoothstep(.04,1.18,i.local_y);
    let down_flare=smoothstep(.25,-.38,N.y)*(1.-root_tight);
    let trunk_amb_ao=mix(.24,1.,root_tight*0.68+root_broad*0.32)*(1.-.32*down_flare);
    let trunk_sun_ao=mix(.18,1.,smoothstep(.02,.56,i.local_y))*(1.-.42*down_flare);
    let leaf_base_ao=mix(.74,1.,smoothstep(.22,1.15,i.local_y));
    let contact_amb=mix(trunk_amb_ao,leaf_base_ao,leaf);
    let contact_sun=mix(trunk_sun_ao,leaf_base_ao,leaf);
    let light=sky_fill*mix(1.06,1.32,leaf)*contact_amb+direct*(lit+transmitted)*contact_sun;
    let ao_depth=mix(.26+tone*1.08,.22+tone*1.16,leaf);
    let col=albedo*light*ao_depth+direct*spec*contact_sun+sky_glint*contact_amb;
    return vec4(valley_air(col, view.world_position, -V, distance(i.p, view.world_position),
        i.clip.xy, sun, sky.xyz, clouds, samp, clouds, false), coverage);
}
