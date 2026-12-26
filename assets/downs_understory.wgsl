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
    @location(3) plant:vec3<f32>,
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
    if !stone && v.uv.y>=-1. {
        let wind=textureSampleLevel(wind_tex,samp,(root.xz-breeze.xy)/sky.w+0.5,0.).xy;
        let flutter=sin(dot(p,vec3(7.,2.,3.))-breeze.z*3.7);
        let bend=select(.053,.086,fern)*height*height;
        let sway=wind*breeze.w*bend*(.78+.22*flutter);
        p+=vec3(sway.x,0.,sway.y);
    }
    o.plant=vec3(seed,height,distance(root.xz,view.world_position.xz));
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

    let canopy=textureSampleLevel(shade_tex,samp,fract(i.p.xz/1024.),0.);
    let clouds=textureSampleLevel(cloud_tex,samp,fract(i.p.xz/520.-sky.xy),0.).r;
    let overcast=smoothstep(.56,.92,sky.z);
    let wet=smoothstep(.72,.96,sky.z);
    let light=(1.-.72*canopy.r)*(1.-.34*day*smoothstep(.84-sky.z,1.12-sky.z,clouds))*(1.-.42*overcast);
    let dusk=(1.-smoothstep(.09,.38,sun_kind.y))*day;
    let sun=mix(vec3(.14,.20,.36),mix(vec3(1.68,1.50,1.18),vec3(2.08,.95,.39),dusk),day);
    var N=normalize(i.N);
    let V=normalize(view.world_position-i.p);
    var albedo=surface.rgb;
    var trans=0.;
    if fern || leaf {
        N=normalize(select(-N,N,N.y>=0.)+vec3(0.,.28,0.));
        trans=.22*max(dot(-V,sun_kind.xyz),0.)*day*(1.-.5*overcast);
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
        albedo*=mix(vec3(.60,.62,.64),vec3(.39,.57,.23),moss)*mix(1.,.60,wet);
    } else {
        albedo*=.88*mix(1.,.62,wet);
    }
    let day_ir=vec3(.209424,.260891,.367083)+vec3(.067170,.088842,.120590)*N.x+vec3(.211683,.262582,.372720)*N.y+vec3(-.059156,-.080388,-.113399)*N.z;
    let dusk_ir=vec3(.309567,.311636,.320766)+vec3(.064866,.052850,.036904)*N.x+vec3(.255104,.272551,.301435)*N.y+vec3(-.126480,-.096465,-.059008)*N.z;
    let night_ir=vec3(.020,.032,.056)+vec3(.012,.018,.034)*max(N.y,0.);
    let fill=mix(night_ir,max(mix(day_ir,dusk_ir,dusk),vec3(.08))*mix(vec3(1.),vec3(.78,.82,.87),overcast*.55),day);
    let ambient=fill*mix(vec3(1.),vec3(.65,.76,.86),canopy.b);
    let irradiance=ambient+sun*light*(max(0.,dot(N,sun_kind.xyz))+trans);
    let H=normalize(sun_kind.xyz+V);
    let fres=pow(1.-clamp(dot(N,V),0.,1.),4.);
    let spec=pow(max(dot(N,H),0.),mix(18.,38.,wet))*(select(.06,.16,fern||leaf)+.24*wet)*light;
    let contact=.54+.46*smoothstep(.01,.53,height);
    return vec4((albedo*irradiance+sun*spec+fill*fres*wet*.22)*contact,1.);
}
