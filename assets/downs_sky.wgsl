// Sunlit European daylight / golden-hour sky with curved-dome cumulus clouds.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::{view, globals}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky_state: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var clouds_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var linear_sampler: sampler;

fn mie_phase(cos_theta: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * 3.14159265 * pow(max(1.0 + g2 - 2.0 * g * cos_theta, 0.001), 1.5));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position);
    let day = clamp(lighting.w, 0.0, 1.0);
    let sun_dir = normalize(lighting.xyz);
    let cos_sun = dot(d, sun_dir);
    let sun = max(cos_sun, 0.0);
    let up = max(d.y, 0.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, lighting.y)) * day;

    let optical = exp(-pow(up, 0.58) * 3.0);
    let zenith = vec3<f32>(0.10, 0.33, 0.78);
    let horizon = vec3<f32>(0.54, 0.70, 0.86);
    let sunset = vec3<f32>(0.84, 0.45, 0.22);

    var day_sky = mix(zenith, horizon, optical);
    day_sky = mix(day_sky, mix(day_sky, sunset, 0.72), dusk * pow(1.0 - up, 2.2));
    let sun_tint = mix(vec3<f32>(1.0, 0.62, 0.30), vec3<f32>(1.0, 0.94, 0.80), smoothstep(0.08, 0.48, lighting.y));
    day_sky += sun_tint * (mie_phase(cos_sun, 0.78) * 0.14 * (0.65 + 0.85 * dusk) + 0.35 * pow(sun, 220.0) + 8.0 * smoothstep(0.99985, 0.99996, sun));

    // Integrate a shallow cumulus layer from base to cap. The broad weather
    // footprint uses the same phase as the wind-driven ground shadows.
    if up>0.012 {
        let slope=d.xz/(up+.14);
        let base=(view.world_position.xz+slope*140.)/520.-sky_state.xy;
        let puff=textureSampleLevel(clouds_tex,linear_sampler,base*14.7,0.).r-.5;
        let fibres=textureSampleLevel(clouds_tex,linear_sampler,base*36.1,0.).r-.5;
        let erosion=puff*.093+fibres*.044;
        let stride=slope*(18./520.);
        let jitter=fract(52.982*fract(dot(in.position.xy,vec2(.06711056,.00583715))));
        let dark=mix(vec3(.21,.29,.43),vec3(.38,.23,.22),dusk);
        let bright=mix(vec3(1.48,1.46,1.40),vec3(1.68,.90,.50),dusk);
        var trans=1.;
        var scatter=vec3(0.);
        for(var i=0;i<9;i++){
            let h=(f32(i)+.32+.36*jitter)/9.;
            let q=base+h*stride+vec2(.32,-.18)*erosion;
            let weather=textureSampleLevel(clouds_tex,linear_sampler,q,0.).r;
            let edge=textureSampleLevel(clouds_tex,linear_sampler,q*3.07+vec2(.055,-.037)*h,0.).r;
            let curl=textureSampleLevel(clouds_tex,linear_sampler,q*7.8+edge*.12-h*.042,0.).r;
            let thickness=weather+.31*(edge-.5)+.11*(curl-.5)+sky_state.z*.9-.987+erosion;
            let density=smoothstep(-.03,.095,thickness-.23*h*h)*smoothstep(.0,.15,h);
            let facing=textureSampleLevel(clouds_tex,linear_sampler,q+sun_dir.xz*.042,0.).r;
            let light=clamp(.13+.98*h+(weather-facing)*1.38+.68*(edge-.5)-.48*thickness+erosion*2.3,.02,1.);
            let extinction=1.-exp(-density*.59);
            let rim=pow(sun,6.)*(1.-density)*.72;
            scatter+=trans*extinction*(mix(dark,bright,light)+sun_tint*rim);
            trans*=1.-extinction;
        }
        day_sky=mix(day_sky,day_sky*trans+scatter,smoothstep(.015,.17,up));
    }

    let night_sky = mix(vec3<f32>(0.008, 0.02, 0.055), vec3<f32>(0.016, 0.034, 0.075), optical);
    var col = mix(night_sky, day_sky, day);

    let fog_day = vec3<f32>(0.52, 0.68, 0.85);
    let fog_night = vec3<f32>(0.008, 0.018, 0.042);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, vec3<f32>(0.88, 0.52, 0.30), dusk * 0.78);
    fog_col += vec3<f32>(1.0, 0.78, 0.46) * pow(sun, 8.0) * (0.08 + 0.38 * dusk) * day;
    let band = 1.0 - smoothstep(-0.02, 0.13, d.y);
    col = mix(col, fog_col, band * 0.88);
    return vec4<f32>(col, 1.0);
}
