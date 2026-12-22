#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::shadows::fetch_spot_shadow
#import bevy_pbr::mesh_view_bindings::{view, globals}

@group(#{MATERIAL_BIND_GROUP}) @binding(1) var mirror_map:texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var mirror_map_sampler:sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;
fn hash(p: vec2<f32>) -> f32 {
    let a = fract(p.xyx * vec3(0.1031, 0.1030, 0.0973));
    let b = a + dot(a, a.yzx + 33.33);
    return fract((b.x + b.y) * b.z);
}

// Value and analytic slope from the same four wave samples.
fn swell(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f*f*(3.0 - 2.0*f);
    let du = 6.0*f*(1.0 - f);
    let a = hash(i);
    let b = hash(i + vec2(1.0, 0.0));
    let c = hash(i + vec2(0.0, 1.0));
    let d = hash(i + vec2(1.0, 1.0));
    let lo = mix(a, b, u.x);
    let hi = mix(c, d, u.x);
    return vec3(mix(lo, hi, u.y), du.x*mix(b-a, d-c, u.y), du.y*(hi-lo));
}

// Rounded stream cobbles: x is dome height, y a per-stone tint, z the seam mask.
// Jittered cell centres give pebble-scale relief instead of a flat value-noise blur.
fn cobble(q:vec2<f32>)->vec3<f32>{
    let i=floor(q);
    let f=q-i;
    // Compare squared distances in the search; only the two survivors are sqrt'd.
    var closest2=64.;
    var next2=64.;
    var tint=0.;
    for(var y:i32=-1;y<=1;y=y+1){
        for(var x:i32=-1;x<=1;x=x+1){
            let c=vec2<f32>(f32(x),f32(y));
            let j=c+vec2<f32>(hash(i+c+vec2(11.7,3.1)),hash(i+c-vec2(7.3,19.2)));
            let d2=dot(j-f,j-f);
            if(d2<closest2){
                next2=closest2;
                closest2=d2;
                tint=hash(i+c+vec2(31.7,5.9));
            }else if(d2<next2){
                next2=d2;
            }
        }
    }
    let closest=sqrt(closest2);
    let next=sqrt(next2);
    let dome=1.-smoothstep(0.02,0.86,closest);
    let seam=smoothstep(0.,0.2,next-closest);
    return vec3(dome*seam,tint,seam);
}

@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> wake: array<vec4<f32>,4>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> beam:vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var<uniform> ray:vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var<uniform> bed:array<vec4<f32>,257>;
fn bottom_depth(q:vec2<u32>)->f32{
 let i=q.x+32u*q.y;
 return bed[i/4u][i%4u];
}
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz;
    let t = globals.time;
    let eye = view.world_position - in.world_position.xyz;
    let v = normalize(eye);
    let footprint = length(fwidth(p));
    let inland = 1.0 - smoothstep(174.0, 238.0, max(abs(p.x), abs(p.y)));
    let drift = vec2(0.13, mix(-0.31, 0.48, inland)) * t;
    let turn = mat2x2<f32>(vec2(0.8, 0.6), vec2(-0.6, 0.8));
    let long_wave = swell(turn * (p-drift) * vec2(0.85, 1.65));
    let q = p - drift + 0.13*long_wave.yz;
    let ripples = swell(q * vec2(3.8, 7.3) + vec2(0.21, 0.32)*t);
    let detail = swell(turn * q * vec2(12.0, 21.0) - vec2(0.6, 0.3)*t);
    var wakeSlope=vec2(0.);
    for(var i=0;i<4;i++){
      let mark=wake[i];
      let age=mark.z;
      if age<1.45 {
        let forward=vec2(cos(mark.w),sin(mark.w));
        let lateral=vec2(-forward.y,forward.x);
        let rel=p-mark.xy-vec2(0.035,0.11)*age;
        let x=dot(rel,forward);
        let y=dot(rel,lateral);
        let ridge=abs(y)+0.42*x-0.32*age-0.045+0.034*ripples.x;
        let fade=(1.-smoothstep(0.04,1.45,age))*smoothstep(-0.58,-0.06,x)*(1.-smoothstep(0.,0.19,x));
        wakeSlope+=(lateral*sign(y)+forward*0.42)*ridge*exp(-ridge*ridge*94.)*fade*2.4;
      }
    }
    let slope = wakeSlope + transpose(turn)*long_wave.yz*0.036
        + ripples.yz*0.045*(1.0-smoothstep(0.035, 0.26, footprint))
        + transpose(turn)*detail.yz*0.029*(1.0-smoothstep(0.008, 0.08, footprint));
    let normal = normalize(vec3(slope.x, mix(0.76, 1.35, inland), slope.y));
    let r = reflect(-v, normal);
    let facing = clamp(dot(v, normal), 0.0, 1.0);
    let fresnel = 0.021 + 0.979*pow(1.0-facing, 5.0);
    let sun = lighting.xyz;
    let alignment = clamp(dot(r, sun), 0.0, 1.0);
    let warmth = vec3(1.0, 0.83, 0.57);
    let haze = vec3(0.59, 0.70, 0.78);
    let sky = mix(haze, vec3(0.055, 0.195, 0.38), sqrt(max(r.y, 0.0)))
        + warmth*0.38*pow(alignment, 12.0);
    let screen=in.position.xy/view.viewport.zw;
    let uv=vec2(screen.x,1.0-screen.y)+slope*vec2(0.052,0.072);
    let reflection=textureSample(mirror_map,mirror_map_sampler,clamp(uv,vec2(0.002),vec2(0.998))).rgb;
    let body=vec3(0.019,0.046,0.031);
    let path=in.world_position.xyz-beam.xyz;
    // Squared range test: past 28 the falloff term is already zero, so the whole
    // spot term (shadow fetch, normalize, sqrt) is skipped when it cannot show.
    var spot=0.;
    let path2=dot(path,path);
    if beam.w>0. && path2<784. {
        let beam_length=sqrt(path2);
        let visible=fetch_spot_shadow(0u,in.world_position,normal,0.1);
        spot=visible*beam.w*smoothstep(0.89,0.984,dot(normalize(path),ray.xyz))*(1.-smoothstep(4.,28.,beam_length));
    }
    let night=clamp(1.-lighting.w,0.,1.);
    let moon=vec3(0.62,0.74,0.96);
    // Moonlight sheen and broken glints keep the surface readable after dusk.
    let glint=pow(alignment,24.)*0.10+pow(alignment,300.)*0.7;
    var color=mix(body*(0.2+0.8*lighting.w),mix(sky*0.045,reflection,lighting.w),0.36+0.64*fresnel)
        +warmth*pow(alignment,600.)*1.3*lighting.w
        +moon*glint*night*(0.35+0.65*fresnel)
        +moon*night*(0.01+0.075*fresnel);
    let grid=clamp(p/1.5-bed[256].xy,vec2(0.),vec2(30.999));
    let cell=vec2<u32>(grid);
    let f=fract(grid);
    let depth=mix(mix(bottom_depth(cell),bottom_depth(cell+vec2(1u,0u)),f.x),
                  mix(bottom_depth(cell+vec2(0u,1u)),bottom_depth(cell+vec2(1u,1u)),f.x),f.y);
    let bottom=clamp(depth,0.,24.);
    let graze=1.-smoothstep(0.05,0.4,footprint);
    let shallow=1.-smoothstep(0.3,2.8,bottom);
    let detail_fade=graze*shallow;
    // Cobble searches, tint and caustics all scale with detail_fade, so deep or
    // distant water skips them instead of paying for a zero contribution.
    var stone=vec3(0.);
    var grit=vec3(0.);
    var sediment=vec3(0.30,0.27,0.21);
    var caustic=0.;
    if(detail_fade>0.01){
        stone=cobble(p*2.05+vec2(0.31,-0.17));
        grit=cobble((p+stone.y*0.7)*5.4-vec2(0.13,0.29));
        sediment=mix(vec3(0.30,0.27,0.21),vec3(0.50,0.47,0.39),clamp(stone.y*0.72+grit.y*0.28,0.,1.));
        // Two drifting wave crests intersect into moving caustic bands on the gravel.
        let c1=swell(p*vec2(4.3,6.1)+vec2(0.17,-0.26)*t).x;
        let c2=swell(turn*p*vec2(5.7,3.9)-vec2(0.21,0.13)*t).x;
        caustic=pow(clamp(1.-abs(c1-c2)*1.8,0.,1.),5.)*detail_fade*stone.z;
    }
    // Pebble crests sit proud of the silt, so they read shallower and clearer.
    let relief=stone.x*0.15+grit.x*0.055;
    color+=sediment*caustic*(0.06+0.34*lighting.w)+warmth*caustic*0.08*lighting.w;
    color+=sediment*0.07*detail_fade*(0.3+0.7*lighting.w);
    let path_length=max(0.04,bottom-relief*detail_fade)/max(0.18,facing);
    let transmission=min(1.,exp(-0.84*path_length)*(1.-fresnel)*(0.45+0.54*spot)
        *mix(1.,0.78+0.5*stone.x,detail_fade*0.6));
    return vec4(color+spot*(vec3(0.035,0.044,0.033)+vec3(1.,0.92,0.76)*pow(max(dot(r,normalize(-path)),0.),70.)*5.)/(1.+0.045*dot(path,path)),clamp(1.-transmission,0.,1.));
}
