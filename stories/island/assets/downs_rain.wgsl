// Dynamic Weather Shader:
//   mode < 0.5: GPU-wrapped slanted falling rain streaks (near crisp drops + mid rain curtains)
//   mode >= 0.5: Soft low-lying valley mist sheets & drifting river-hollow wisps

#import bevy_pbr::{
    forward_io::Vertex,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky_state: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> weather: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> wind_time: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var clouds_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var linear_sampler: sampler;

const PI: f32 = 3.14159265;

struct WeatherOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) info: vec4<f32>, // x = alpha_mul, y = mode_sub, z = dist, w = phase
}

fn cull_out() -> WeatherOut {
    var out: WeatherOut;
    out.clip_position = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    out.world_pos = vec3<f32>(0.0);
    out.uv = vec2<f32>(0.0);
    out.info = vec4<f32>(0.0);
    return out;
}

@vertex
fn vertex(v: Vertex) -> WeatherOut {
    let rain_i = weather.x;
    let overcast = weather.y;
    let mode = weather.w;
    let t = wind_time.z;
    let mist_d = wind_time.w;

    // Never render rain streaks or surface mist while camera is underwater.
    if view.world_position.y < -0.05 {
        return cull_out();
    }
    let cam_above = smoothstep(-0.05, 0.08, view.world_position.y);

    if mode < 0.5 {
        // === MODE 0: CAMERA-WRAPPED SLANTED RAIN STREAKS ===
        if rain_i < 0.005 {
            return cull_out();
        }
        let speed_seed = v.color.x;
        let len_seed = v.color.y;
        let alpha_seed = v.color.z;
        let is_far = v.color.w > 0.5;

        // Gradually bring in more streaks as rain ramps up from drizzle to downpour.
        let active_cutoff = rain_i * 1.12;
        if alpha_seed > active_cutoff {
            return cull_out();
        }
        let ramp = smoothstep(active_cutoff, max(active_cutoff - 0.18, 0.0), alpha_seed);

        let box_size = select(vec3<f32>(24.0, 16.0, 24.0), vec3<f32>(62.0, 26.0, 62.0), is_far);
        let fall_speed = (15.5 + 7.5 * speed_seed) * select(1.0, 1.12, is_far);
        let wind_vel = wind_time.xy * (2.6 + 2.2 * sky_state.w);

        let flow = vec3<f32>(wind_vel.x, -fall_speed, wind_vel.y) * t;
        let wrapped = fract((v.position * box_size + flow - view.world_position) / box_size) - 0.5;
        let center = view.world_position + wrapped * box_size;

        let edge_xz = 1.0 - smoothstep(0.32, 0.49, max(abs(wrapped.x), abs(wrapped.z)));
        let edge_y = 1.0 - smoothstep(0.34, 0.49, abs(wrapped.y));
        let to_cam = view.world_position - center;
        let cam_d = length(to_cam);
        let near_fade = smoothstep(1.8, 4.2, cam_d);
        let ground_fade = smoothstep(0.02, 0.48, center.y);

        let alpha_mul = ramp * edge_xz * edge_y * near_fade * ground_fade * cam_above * rain_i * select(0.42, 0.22, is_far);
        if alpha_mul < 0.003 {
            return cull_out();
        }

        let fall_dir = normalize(vec3<f32>(wind_vel.x, -fall_speed, wind_vel.y));
        let view_dir = to_cam / max(cam_d, 0.001);
        var side = cross(view_dir, fall_dir);
        let side_len = length(side);
        if side_len < 0.001 {
            side = vec3<f32>(1.0, 0.0, 0.0);
        } else {
            side = side / side_len;
        }

        let streak_len = (0.52 + 0.54 * len_seed) * select(1.0, 1.55, is_far) * (0.78 + 0.28 * rain_i);
        let half_w = select(0.0052 + 0.00052 * cam_d, 0.011 + 0.00085 * cam_d, is_far);

        let world_pos = center
            + side * (v.uv.x * half_w)
            + fall_dir * ((v.uv.y - 0.5) * streak_len);

        var out: WeatherOut;
        out.clip_position = position_world_to_clip(world_pos);
        out.world_pos = world_pos;
        out.uv = v.uv;
        out.info = vec4<f32>(alpha_mul, select(0.0, 1.0, is_far), cam_d, speed_seed);
        return out;
    } else {
        // === MODE 1: VALLEY MIST RIBBONS & DRIFTING RIVER-HOLLOW WISPS ===
        if mist_d < 0.005 {
            return cull_out();
        }
        let is_wisp = v.color.w > 0.5;
        var world_pos = v.position;
        var alpha_mul = 0.0;
        var uv_out = v.uv;
        var sub_kind = 2.0;

        if !is_wisp {
            // Undulating low-lying mist ribbon hugging the river valley hollow.
            let layer_h = v.color.x;
            let base_op = v.color.y;
            let wave = sin(world_pos.x * 0.026 + t * 0.28 + layer_h * 3.1) * 0.55
                     + cos(world_pos.z * 0.019 - t * 0.22) * 0.45;
            world_pos.y += wave;
            let dist = length(world_pos - view.world_position);
            let near_fade = smoothstep(14.0, 44.0, dist);
            let far_fade = 1.0 - smoothstep(260.0, 460.0, dist);
            alpha_mul = base_op * mist_d * near_fade * far_fade * cam_above * (0.75 + 0.35 * overcast);
            sub_kind = 2.0;
        } else {
            // Soft drifting mist wisp billboard floating along the river hollow.
            let phase = v.color.x;
            let drift_spd = v.color.y;
            let base_op = v.color.z;
            let drift_off = vec3<f32>(
                sin(t * 0.09 * drift_spd + phase) * 14.0 + wind_time.x * sin(t * 0.06 + phase) * 10.0,
                sin(t * 0.18 + phase * 1.7) * 0.75,
                cos(t * 0.08 * drift_spd + phase * 1.3) * 14.0 + wind_time.y * sin(t * 0.06 + phase) * 10.0,
            );
            let center = v.position + drift_off;
            let to_cam = view.world_position - center;
            let dist = length(to_cam);
            let near_fade = smoothstep(12.0, 36.0, dist);
            let far_fade = 1.0 - smoothstep(240.0, 440.0, dist);
            alpha_mul = base_op * mist_d * near_fade * far_fade * cam_above;

            let flat_dir = normalize(vec3<f32>(to_cam.x, 0.0, to_cam.z) + vec3<f32>(0.0001, 0.0, 0.0));
            let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), flat_dir));
            let up = vec3<f32>(0.0, 1.0, 0.0);
            let hw = v.normal.x;
            let hh = v.normal.y;
            world_pos = center + right * (v.uv.x * hw) + up * (v.uv.y * hh);
            uv_out = v.uv;
            sub_kind = 3.0;
        }

        if alpha_mul < 0.002 {
            return cull_out();
        }
        var out: WeatherOut;
        out.clip_position = position_world_to_clip(world_pos);
        out.world_pos = world_pos;
        out.uv = uv_out;
        out.info = vec4<f32>(alpha_mul, sub_kind, length(world_pos - view.world_position), v.color.x);
        return out;
    }
}

@fragment
fn fragment(in: WeatherOut) -> @location(0) vec4<f32> {
    // Hard clip rain streaks and mist at the water surface y = 0.0 and suppress underwater.
    if view.world_position.y < -0.05 || in.world_pos.y <= 0.0 {
        discard;
    }
    let alpha_mul = in.info.x;
    if alpha_mul < 0.002 {
        discard;
    }
    let sub_kind = in.info.y;
    let sun_dir = normalize(lighting.xyz);
    let day = clamp(lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, lighting.y)) * day;
    let view_dir = normalize(in.world_pos - view.world_position);
    let sun_scatter = pow(max(dot(view_dir, sun_dir), 0.0), 4.0);

    if sub_kind < 1.5 {
        // === RAIN STREAK FRAGMENT ===
        let u = in.uv.x; // [-1, 1]
        let v = in.uv.y; // [0, 1]
        let core = exp(-u * u * 5.2);
        let taper = pow(max(sin(v * PI), 0.0), 0.72);
        // Subtle brighter leading droplet head toward bottom of streak
        let head = 0.82 + 0.30 * smoothstep(0.55, 0.92, 1.0 - v);
        let surface_fade = smoothstep(0.0, 0.14, in.world_pos.y);
        let a = core * taper * alpha_mul * surface_fade;
        if a < 0.004 {
            discard;
        }
        let base_day = mix(vec3<f32>(0.76, 0.81, 0.86), vec3<f32>(0.88, 0.72, 0.60), dusk * 0.65);
        let backlit = vec3<f32>(0.96, 0.99, 1.04) * (0.14 + 0.34 * sun_scatter);
        let col = (base_day * (0.28 + 0.74 * day) + backlit * day) * head;
        return vec4<f32>(col, clamp(a, 0.0, 0.56));
    } else {
        // === VALLEY MIST FRAGMENT ===
        let t = wind_time.z;
        let wind_drift = wind_time.xy * (t * 0.0085);
        let n1 = textureSampleLevel(clouds_tex, linear_sampler, in.world_pos.xz * 0.0052 - wind_drift, 0.0).r;
        let n2 = textureSampleLevel(clouds_tex, linear_sampler, in.world_pos.xz * 0.0115 - wind_drift * 1.65 + vec2<f32>(0.37, 0.61), 0.0).r;
        let vapor = smoothstep(0.20, 0.80, n1 * 0.62 + n2 * 0.38);

        var mask = 0.0;
        if sub_kind < 2.5 {
            // Valley mist ribbon: soft cross-valley, longitudinal, and grazing-angle feathering (zero flat horizon seam!)
            let across = abs(in.uv.x * 2.0 - 1.0);
            let along = abs(in.uv.y * 2.0 - 1.0);
            let edge_u = 1.0 - smoothstep(0.15, 1.0, across);
            let edge_v = 1.0 - smoothstep(0.65, 1.0, along);
            let graze = smoothstep(0.05, 0.24, abs(view_dir.y));
            mask = edge_u * edge_v * graze * (0.45 + 0.55 * vapor);
        } else {
            // Volumetric drifting wisp puff (smooth Gaussian falloff in all directions, zero hard seams)
            let r2 = dot(in.uv, in.uv);
            let radial = exp(-r2 * 2.5) * (1.0 - smoothstep(0.50, 1.0, sqrt(r2)));
            mask = radial * (0.45 + 0.55 * vapor);
        }

        let a = clamp(mask * alpha_mul, 0.0, 0.44);
        if a < 0.003 {
            discard;
        }

        let mist_day = mix(vec3<f32>(0.64, 0.69, 0.74), vec3<f32>(0.58, 0.62, 0.67), weather.y);
        var mist_col = mix(vec3<f32>(0.02, 0.03, 0.05), mist_day, day);
        mist_col = mix(mist_col, vec3<f32>(0.80, 0.62, 0.50), dusk * 0.72);
        mist_col += vec3<f32>(0.90, 0.88, 0.82) * sun_scatter * 0.14 * day * (1.0 - 0.55 * weather.x);
        return vec4<f32>(mist_col, a);
    }
}
