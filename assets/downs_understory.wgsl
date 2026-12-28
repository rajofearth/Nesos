#import "downs_grass.wgsl"::local_wind_gust
#import "downs_sky.wgsl"::{cloud_plane, valley_air, canopy_shadow, grove_fill}
#import bevy_pbr::{forward_io::Vertex,mesh_functions,mesh_view_bindings::view,view_transformations::position_world_to_clip}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> sun_kind: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> breeze: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var surface_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var samp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var shade_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var wind_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var cloud_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var<uniform> sky: vec4<f32>;

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) p:vec3<f32>,
    @location(1) uv:vec2<f32>,
    @location(2) N:vec3<f32>,
    @location(3) plant:vec4<f32>, // x = seed, y = height, z = dist, w = radial arm from root
}

@vertex
fn vertex(v:Vertex)->Varyings{
    var o:Varyings;
    let m=mesh_functions::get_world_from_local(v.instance_index);
    var p=mesh_functions::mesh_position_local_to_world(m,vec4(v.position,1.)).xyz;
    let root=m[3].xyz;
    let kind=floor(sun_kind.w);
    let fern=kind<0.5;
    let stone=abs(kind-1.)<0.5;
    let seed=fract(dot(root.xz,vec2(0.271,0.522)));
    let height=max(p.y-root.y,0.);
    let arm_r=length(p.xz-root.xz);
    if !stone && v.uv.y>=-1. {
        let field=textureSampleLevel(wind_tex,samp,(root.xz-breeze.xy)/sky.w+0.5,0.);
        let wind_scale=0.52+0.48*breeze.w;
        let gust=local_wind_gust(root.xz,breeze.z,field.xy*wind_scale,field.z);
        let drive=gust*inverseSqrt(1.+.45*dot(gust,gust));
        let side=vec2(-drive.y,drive.x);
        let arm=p.xz-root.xz;
        let phase=dot(arm,vec2(3.6,2.4))+seed*6.28;
        // Unhurried hierarchical frond sway matching the calmer meadow breeze
        let bend=drive*select(.048,.115,fern)*min(height*height,1.65);
        let reach=saturate(arm_r*1.6)*smoothstep(.02,.42,height);
        let bob=sin(phase-breeze.z*1.75)*reach;
        let tip=select(saturate(v.uv.x)*step(0.,v.uv.y),reach,fern);
        let ripple=sin(phase*2.2+height*4.0-breeze.z*5.2)*tip;
        let sway=bend+side*(.022*bob+.009*ripple);
        let drop=(.014*bob+.006*ripple)*length(drive)-.24*length(bend);
        p+=vec3(sway.x,drop,sway.y);
    }
    o.plant=vec4(seed,height,distance(root.xz,view.world_position.xz),arm_r);
    o.p=p;
    o.uv=v.uv;
    o.N=normalize((m*vec4(v.normal,0.)).xyz);
    o.clip=position_world_to_clip(p);
    if o.plant.z>29. {o.clip=vec4(0.,0.,-1.,1.);}
    return o;
}

@fragment
fn fragment(i:Varyings)->@location(0) vec4<f32>{
    let seed=i.plant.x;
    let height=i.plant.y;
    let dist=i.plant.z;
    let arm_r=i.plant.w;
    let kind=floor(sun_kind.w);
    let day=clamp(fract(sun_kind.w)/0.99,0.,1.);
    let fern=kind<0.5;
    let stone=abs(kind-1.)<0.5;
    let leaf=kind>1.5 && i.uv.y>=0.;
    let surface=textureSample(surface_tex,samp,i.uv);
    if fern && surface.a<.48 {discard;}
    if dist>22. {
        let px=fract(52.982*fract(dot(i.clip.xy,vec2(.06711056,.00583715))));
        if px<smoothstep(22.,29.,dist) {discard;}
    }

    let shade=canopy_shadow(shade_tex,samp,i.p.xz,sun_kind.xyz,false);
#ifdef WEB_PERF
    let clouds=0.5;
#else
    let clouds=textureSampleLevel(cloud_tex,samp,fract(cloud_plane(i.p,sun_kind.xyz)-sky.xy),0.).r;
#endif
    let overcast=smoothstep(.56,.92,sky.z);
    let wet=smoothstep(.72,.96,sky.z);
    let light=shade.x*(1.-.42*day*smoothstep(.84-sky.z,1.12-sky.z,clouds))*(1.-.42*overcast);
    let dusk=(1.-smoothstep(.09,.38,sun_kind.y))*day;
    let sun=mix(vec3(.14,.20,.36),mix(vec3(1.68,1.50,1.18),vec3(2.08,.95,.39),dusk),day);
    var N=normalize(i.N);
    let V=normalize(view.world_position-i.p);
    let raw_ny=N.y;
    var albedo=surface.rgb;
    var trans=0.;
    if fern || leaf {
        N=normalize(select(-N,N,N.y>=0.)+vec3(0.,.28,0.));
        trans=.28*max(dot(-V,sun_kind.xyz),0.)*day*(1.-.5*overcast)*smoothstep(.08,.48,height+arm_r*.5);
        if fern {
            albedo*=mix(vec3(.61,.82,.58),vec3(.86,.94,.63),seed);
        } else {
            let vein=1.-smoothstep(.01,.085,i.uv.y);
            let veins=sin((i.uv.x-i.uv.y*.21)*48.);
            albedo=mix(vec3(.028,.071,.017),vec3(.108,.164,.048),seed);
            albedo*=.76+.24*i.uv.x+.27*vein+.057*veins;
        }
        albedo*=mix(1.,.82,wet);
    } else if stone {
        let moss=smoothstep(.36,.88,N.y+seed*.35);
        let soil_collar=1.-smoothstep(.02,.28,height);
        albedo*=mix(vec3(.60,.62,.64),vec3(.39,.57,.23),moss)*mix(1.,.60,wet);
        // Subtle damp earthy soil-line stain where boulders embed into the woodland floor
        albedo=mix(albedo,albedo*vec3(.56,.58,.44),soil_collar*.55);
    } else {
        let log_under=smoothstep(.18,-.42,raw_ny)*(1.-smoothstep(.04,.38,height));
        albedo*=.88*mix(1.,.62,wet);
        // Damp forest-floor loam & moss contact darkening along fallen deadfall log undersides
        albedo=mix(albedo,albedo*vec3(.48,.56,.38),log_under*.65);
    }
    let day_ir=vec3(.209424,.260891,.367083)+vec3(.067170,.088842,.120590)*N.x+vec3(.211683,.262582,.372720)*N.y+vec3(-.059156,-.080388,-.113399)*N.z;
    let dusk_ir=vec3(.309567,.311636,.320766)+vec3(.064866,.052850,.036904)*N.x+vec3(.255104,.272551,.301435)*N.y+vec3(-.126480,-.096465,-.059008)*N.z;
    let night_ir=vec3(.020,.032,.056)+vec3(.012,.018,.034)*max(N.y,0.);
    let fill=mix(night_ir,max(mix(day_ir,dusk_ir,dusk),vec3(.08))*mix(vec3(1.),vec3(.78,.82,.87),overcast*.55),day);
    // Grounded contact AO + normal-weighted earth bounce so rocks, logs, and ferns sit firmly in the soil
    let down_face=smoothstep(.35,-.45,raw_ny);
    let skirt_ao=smoothstep(.01,.44,height);
    var contact_amb=mix(.30,1.,skirt_ao);
    var contact_sun=mix(.22,1.,smoothstep(.02,.48,height));
    if fern {
        // Deep shadowed fern rosette heart opening cleanly to sunlit outer arching fronds
        let heart=smoothstep(.04,.42,arm_r)*0.55+smoothstep(.02,.38,height)*0.45;
        contact_amb=mix(.26,1.,saturate(heart));
        contact_sun=mix(.18,1.,smoothstep(.04,.50,height+arm_r*.35));
    } else if stone {
        // Strong skirt + overhang crease shadow where boulder meets terrain
        let overhang=1.-.58*down_face*(1.-smoothstep(.08,.56,height));
        contact_amb=mix(.24,1.,skirt_ao)*overhang;
        contact_sun=mix(.18,1.,smoothstep(.02,.42,height))*mix(1.,.42,down_face);
    } else if !leaf {
        // Deadfall log belly contact shadow along ground seam
        let belly=1.-.64*down_face*(1.-smoothstep(.06,.45,height));
        contact_amb=mix(.24,1.,smoothstep(.01,.34,height))*belly;
        contact_sun=mix(.16,1.,smoothstep(.02,.38,height))*mix(1.,.38,down_face);
    } else {
        // Bramble brush inner base occlusion
        let bush_core=smoothstep(.05,.46,height+arm_r*.28);
        contact_amb=mix(.34,1.,bush_core);
        contact_sun=mix(.24,1.,bush_core);
    }
    let earth_bounce=vec3(.048,.062,.028)*day*grove_fill(shade);
    let ambient=mix(fill*grove_fill(shade),earth_bounce,down_face*(1.-skirt_ao)*.55)*contact_amb;
    let direct_ir=sun*light*(max(0.,dot(N,sun_kind.xyz))+trans)*contact_sun;
    let H=normalize(sun_kind.xyz+V);
    let fres=pow(1.-clamp(dot(N,V),0.,1.),4.);
    let spec=pow(max(dot(N,H),0.),mix(18.,38.,wet))*(select(.06,.16,fern||leaf)+.24*wet)*light*contact_sun;
    let col=albedo*(ambient+direct_ir)+sun*spec+fill*fres*wet*.22*contact_amb;
    return vec4(valley_air(col,view.world_position,-V,distance(i.p,view.world_position),
        i.clip.xy,vec4(sun_kind.xyz,day),sky.xyz,cloud_tex,samp,shade_tex,true),1.);
}
