#import bevy_pbr::{forward_io::{Vertex,VertexOutput}, mesh_functions, view_transformations::position_world_to_clip}
#import bevy_pbr::mesh_view_bindings::{view_transmission_texture,view_transmission_sampler}
#import bevy_pbr::shadows::fetch_spot_shadow
#import bevy_pbr::mesh_view_bindings::{view, globals, fog}

@group(#{MATERIAL_BIND_GROUP}) @binding(106) var clouds: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var cloud_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var<uniform> sky_state: vec4<f32>;
fn shade(pos: vec3<f32>) -> f32 {
    let density = textureSampleLevel(clouds, cloud_sampler, pos.xz / 512.0 - sky_state.xy, 0.0).r;
    return 1.0 - 0.26 * sky_state.w * smoothstep(0.91 - sky_state.z, 1.19 - sky_state.z, density);
}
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
    let dome=pow(max(1.-smoothstep(0.02,0.86,closest),0.),1.3);
    let seam=smoothstep(0.,0.2,next-closest);
    return vec3(dome*seam,tint,seam);
}

@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> wake: array<vec4<f32>,4>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> beam:vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var<uniform> ray:vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var<uniform> bed:array<vec4<f32>,257>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var<uniform> waves:array<vec4<f32>,513>;
fn wave_slope(i:u32)->vec2<f32>{
    let pair=waves[i/2u];
    return select(pair.xy,pair.zw,i%2u==1u);
}
fn patch_slope(p:vec2<f32>)->vec2<f32>{
    let wave_info=waves[512];
    let q=(p-wave_info.xy)*wave_info.z;
    let edge=max(abs(q.x-15.5),abs(q.y-15.5));
    if wave_info.w<=0. || edge>=14.5 {return vec2(0.);}
    let i=u32(q.x)+32u*u32(q.y);
    let f=fract(q);
    let a=mix(wave_slope(i),wave_slope(i+1u),f.x);
    let b=mix(wave_slope(i+32u),wave_slope(i+33u),f.x);
    return mix(a,b,f.y)*(1.-smoothstep(11.,14.5,edge))*wave_info.w;
}
fn bottom_depth(q:vec2<u32>)->f32{
 let i=q.x+32u*q.y;
 return bed[i/4u][i%4u];
}
@vertex
fn vertex(v:Vertex)->VertexOutput {
    var out:VertexOutput;
    let model=mesh_functions::get_world_from_local(v.instance_index);
    // Pack more vertices into the near 12 metres without shrinking the lake.
    let a=abs(v.position.xz)/130.0;
    let q=v.position.xz*(0.092+0.908*a*a);
    var pos=mesh_functions::mesh_position_local_to_world(model,vec4(q.x,0.0,q.y,1.0));
    let near=1.0-smoothstep(13.0,38.0,length(q));
    let field=swell(pos.xz*vec2(0.49,0.82)-vec2(0.11,0.48)*globals.time);
    pos.y+=(field.x-0.5)*0.032*near;
    out.world_position=pos;
    out.position=position_world_to_clip(pos.xyz);
    out.world_normal=vec3(0.0,1.0,0.0);
    out.uv=v.uv;
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index=v.instance_index;
#endif
    return out;
}
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz;
    let t = globals.time;
    let eye = view.world_position - in.world_position.xyz;
    let v = normalize(eye);
    let footprint = length(fwidth(p));
    let inland = 1.0 - smoothstep(174.0, 238.0, max(abs(p.x), abs(p.y)));
    let turn = mat2x2<f32>(vec2(0.8, 0.6), vec2(-0.6, 0.8));
    // Two-phase advection: a low-frequency spatial clock staggers the resets,
    // and each phase's sample is offset upstream so features travel downstream.
    // The triangular weights sum to one and vanish exactly at a reset.
    let clock_field = swell(p * 0.027 + vec2(19.3, 7.7));
    let cycle = t / 2.6 + 2.0 * (clock_field.x - 0.5);
    let phase_a = fract(cycle);
    let phase_b = fract(cycle + 0.5);
    let weight_a = 1.0 - abs(2.0 * phase_a - 1.0);
    let weight_b = 1.0 - abs(2.0 * phase_b - 1.0);
    let bend_sin = 0.814 * cos(p.y * 0.22) + 0.532 * cos(p.y * 0.38);
    let bend = clamp(0.40 * bend_sin + 0.35 * clock_field.z, -0.60, 0.60);
    let downstream = normalize(vec2(bend, 1.0));
    let flow_speed = mix(0.45, 1.05, inland);
    let adv_a = p - downstream * (flow_speed * 2.6 * (phase_a - 0.5));
    let adv_b = p - downstream * (flow_speed * 2.6 * (phase_b - 0.5)) + vec2(1.9, 3.3);
    let long_a = swell(turn * adv_a * vec2(0.85, 1.35));
    let long_b = swell(turn * adv_b * vec2(0.85, 1.35));
    let long_wave = long_a * weight_a + long_b * weight_b;
    let q_a = adv_a + 0.13 * long_a.yz;
    let q_b = adv_b + 0.13 * long_b.yz;
    let ripple_freq = vec2(4.2, 5.1);
    let moving_ripples = swell(q_a * ripple_freq) * weight_a
        + swell(q_b * ripple_freq) * weight_b;
    let ripples = moving_ripples * 0.72
        + swell(turn * (p * 1.27 + vec2(7.7, 2.1)) * vec2(4.6, 5.4)) * 0.45;
    let detail = swell(turn * q_a * vec2(11.0, 14.5)) * weight_a
        + swell(turn * q_b * vec2(11.0, 14.5)) * weight_b;
    var wakeSlope=patch_slope(p);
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
    let ripple_fade = 1.0 - smoothstep(0.04, 0.32, footprint);
    let fine_fade = 1.0 - smoothstep(0.010, 0.09, footprint);
    let chop = vec2(sin(p.x*4.1+p.y*7.3-t*2.4+long_wave.x*3.1),
        cos(p.y*9.6-p.x*2.6-t*3.7+long_wave.x*4.7));
    let slope = wakeSlope + chop*0.028*ripple_fade + transpose(turn)*long_wave.yz*0.034
        + ripples.yz*0.043*ripple_fade
        + transpose(turn)*detail.yz*0.027*fine_fade;
    let normal = normalize(vec3(slope.x, mix(0.76, 1.35, inland), slope.y));
    let r = reflect(-v, normal);
    let facing = clamp(dot(v, normal), 0.0, 1.0);
    let fresnel = 0.021 + 0.979*pow(1.0-facing, 5.0);
    let sun = normalize(lighting.xyz);
    let day = clamp(lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.10, 0.50, lighting.y)) * day;
    let alignment = clamp(dot(r, sun), 0.0, 1.0);
    let warmth = vec3(1.0, 0.83, 0.57);
    let haze_day = vec3(0.40, 0.53, 0.66);
    let haze_night = vec3(0.004, 0.008, 0.025);
    var haze = mix(haze_night, haze_day, day);
    haze = mix(haze, haze * vec3(1.18, 0.92, 0.72) + vec3(0.05, 0.015, 0.0), dusk);
    let zenith_day = vec3(0.095, 0.28, 0.64);
    let zenith_night = vec3(0.006, 0.018, 0.052);
    let sky = mix(haze, mix(zenith_night, zenith_day, day), pow(max(r.y, 0.0), 0.58))
        + warmth * (0.28 + 0.42 * dusk) * pow(alignment, 12.0) * day;
    let cloud_sh = shade(in.world_position.xyz);
    let screen=in.position.xy/view.viewport.zw;
    let refl_fade=1.0-smoothstep(0.08,0.5,footprint);
    let refl_slope=clamp(slope,vec2(-0.5),vec2(0.5))*(0.32+0.68*refl_fade);
    let uv=vec2(screen.x,1.0-screen.y)+refl_slope*vec2(0.059,0.093);
    let uv_c=clamp(uv,vec2(0.002),vec2(0.998));
    let edge_fade=smoothstep(0.0,0.04,uv.x)*(1.0-smoothstep(0.96,1.0,uv.x))
        *smoothstep(0.0,0.05,uv.y)*(1.0-smoothstep(0.95,1.0,uv.y));
    let reflection=mix(sky,textureSample(mirror_map,mirror_map_sampler,uv_c).rgb,edge_fade);
    let body=vec3(0.012,0.081,0.075);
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
    var color=mix(body*(0.2+0.8*day),mix(sky,reflection,day),0.17+0.83*fresnel)
        +warmth*pow(alignment,600.)*1.3*day
        +moon*glint*night*(0.35+0.65*fresnel)
        +moon*night*(0.01+0.075*fresnel);
    let grid=clamp(p/1.5-bed[256].xy,vec2(0.),vec2(30.999));
    let cell=vec2<u32>(grid);
    let f=fract(grid);
    let depth=mix(mix(bottom_depth(cell),bottom_depth(cell+vec2(1u,0u)),f.x),
                  mix(bottom_depth(cell+vec2(0u,1u)),bottom_depth(cell+vec2(1u,1u)),f.x),f.y);
    let grid_edge=max(abs(grid.x-15.5),abs(grid.y-15.5));
    let bottom=mix(clamp(depth,0.,24.),3.0,smoothstep(12.5,15.5,grid_edge));
    let graze=1.-smoothstep(0.05,0.4,footprint);
    let shallow=1.-smoothstep(0.3,2.8,bottom);
    let detail_fade=graze*shallow;
    // Cobble searches, tint and caustics all scale with detail_fade, so deep or
    // distant water skips them instead of paying for a zero contribution.
    var stone=vec3(0.);
    var grit=vec3(0.);
    var sediment=vec3(0.32,0.29,0.23);
    var caustic=0.;
    if(detail_fade>0.01){
        stone=cobble(p*1.65+vec2(0.31,-0.17));
        grit=cobble((p+stone.y*0.55)*4.3-vec2(0.13,0.29));
        sediment=mix(vec3(0.32,0.29,0.23),vec3(0.43,0.40,0.33),clamp(stone.y*0.70+grit.y*0.30,0.,1.)*0.72);
        // Caustic focus from the moving ripple slope using a small finite-
        // difference step well inside a ripple wavelength so caustics never
        // alias into diagonal zebra stripes.
        let probe_e=clamp(footprint*0.45,0.025,0.055);
        let probe_fade=1.-smoothstep(0.035,0.16,footprint);
        let moving_slope=moving_ripples.yz*ripple_freq;
        let probe_xs=(swell((q_a+vec2(probe_e,0.))*ripple_freq).yz*weight_a
            +swell((q_b+vec2(probe_e,0.))*ripple_freq).yz*weight_b)*ripple_freq;
        let probe_zs=(swell((q_a+vec2(0.,probe_e))*ripple_freq).yz*weight_a
            +swell((q_b+vec2(0.,probe_e))*ripple_freq).yz*weight_b)*ripple_freq;
        let divergence=(probe_xs.x-moving_slope.x)/probe_e+(probe_zs.y-moving_slope.y)/probe_e;
        let focus=clamp(1./max(0.55,1.+0.0045*divergence),0.,1.9);
        let depth_gate=1.-smoothstep(0.5,2.2,bottom);
        caustic=max(focus-1.,0.)*detail_fade*probe_fade*depth_gate*(0.55+0.45*stone.x);
    }
    // Pebble crests sit proud of the silt, so they read shallower and clearer.
    let relief=stone.x*0.09+grit.x*0.035;
    color+=sediment*caustic*(0.04+0.18*day)+warmth*caustic*0.035*day;
    let mineral = mix(vec3(0.022,0.036,0.031),sediment,0.14+0.62*stone.x+0.24*grit.x);
    let bed_light = (0.25+0.75*grit.z)*(0.42+0.58*stone.z);
    color+=mineral*bed_light*0.16*detail_fade*(0.06+0.94*day);
    // Subtle frothy edge foam where shallow flow meets the gravel bank.
    let edge_foam=(1.-smoothstep(0.015,0.14,bottom))*smoothstep(0.32,0.78,moving_ripples.x+0.25*detail.x)*detail_fade;
    let foam_col=mix(vec3(0.08,0.11,0.16),vec3(0.76,0.80,0.82),day);
    color=mix(color,foam_col,edge_foam*0.28);
    let path_length=max(0.04,bottom-relief*detail_fade)/max(0.18,facing);
    // The opaque pass already contains the stones, reeds, and fish below the surface.
    let refracted=refract(-v,normal,1.0/1.333);
    let flat_ray=refract(-v,vec3(0.,1.,0.),1.0/1.333);
    let offset=(refracted-flat_ray)*min(bottom,1.6);
    let bent=position_world_to_clip(in.world_position.xyz+offset);
    let shifted=bent.xy/max(0.001,bent.w)*vec2(0.5,-0.5)+0.5;
    let safe_uv=clamp(mix(screen,shifted,edge_fade*smoothstep(0.02,0.25,bottom)),vec2(0.001),vec2(0.999));
    let through=textureSampleLevel(view_transmission_texture,view_transmission_sampler,safe_uv,0.0).rgb;
    let transmission=exp(-vec3(0.89,0.42,0.32)*path_length)*(1.-fresnel);
    let film=1.-smoothstep(0.0,0.07,bottom);
    let glancing=pow(1.-facing,3.);
    let surface=mix(color,reflection,film*glancing*0.32);
    let out_rgb=mix(surface*cloud_sh,through,transmission*0.82)+spot*(vec3(0.035,0.044,0.033)+vec3(1.,0.92,0.76)*pow(max(dot(r,normalize(-path)),0.),70.)*5.)/(1.+0.045*dot(path,path));
    // Distance haze matching sky.wgsl and ridge.wgsl (bypasses broken apply_fog on Adreno VK).
    let view_dist=length(eye);
    let fog_density=max(fog.be.x*0.68,0.004);
    let fog_t=clamp(1.-exp(-view_dist*fog_density),0.,0.96);
    // Integrate a low exponential mist layer along the eye-to-water ray.
    let height_k=max(0.001,abs(eye.y)*0.82);
    let column=view_dist*(1.-exp(-height_k))/height_k;
    let mist=1.-exp(-column*(0.0015+0.015*dusk)*(0.75+0.4*clock_field.x));
    let fogged=mix(mix(out_rgb,haze,fog_t),haze,mist);
    return vec4(fogged,1.0);
}
