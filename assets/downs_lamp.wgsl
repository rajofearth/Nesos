#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

struct Pool {
    world_from_clip: mat4x4<f32>,
    walker: vec4<f32>,
    sun: vec4<f32>,
    lamp: vec4<f32>,
    beam: vec4<f32>,
}
@group(0) @binding(0) var scene: texture_2d<f32>;
#ifdef MULTISAMPLED
@group(0) @binding(1) var depth: texture_depth_multisampled_2d;
#else
@group(0) @binding(1) var depth: texture_depth_2d;
#endif
@group(0) @binding(2) var<uniform> pool: Pool;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.position.xy);
    let src = textureLoad(scene, pixel, 0);
    let z = textureLoad(depth, pixel, 0);
    if z < 0.005 { return src; }
    let clip = vec4<f32>(in.uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), z, 1.0);
    let world = pool.world_from_clip * clip;
    let p = world.xyz / world.w;
    var rgb = src.rgb;
    if pool.walker.w > 0.001 {
        let delta = p.xz - pool.walker.xz;
        let projection = -pool.sun.xz / max(pool.sun.y, 0.32) * 1.48;
        let t = clamp(dot(delta, projection) / max(dot(projection, projection), 0.01), 0.0, 1.0);
        let side = length(delta - projection*t);
        let receiver = 1.0 - smoothstep(0.27, 0.73, p.y - pool.walker.y);
        let contact = 0.54 * exp(-7.0 * dot(delta, delta));
        let shadow = 0.42 * pool.sun.w * (1.0 - smoothstep(0.12, 0.33 + t*0.19, side));
        let above_water = smoothstep(0.02, 0.14, p.y);
        rgb *= 1.0 - receiver * (shadow + contact) * pool.walker.w * above_water;
    }
    if pool.lamp.w > 0.005 {
        let ray = p - pool.lamp.xyz;
        let d2 = max(0.0001, dot(ray,ray));
        let axis = dot(ray * inverseSqrt(d2), pool.beam.xyz);
        let cone = smoothstep(0.83, 0.96, axis) + 0.8 * smoothstep(0.96, 1.0, axis);
        let power = pool.lamp.w * smoothstep(0.08, 0.58, d2) * (cone * 17.0 + 0.98) / (d2 + 1.3);
        // Restore the diffuse response from the moonlit HDR buffer before tinting.
        let reflectance = clamp(rgb * mix(vec3<f32>(12.0, 7.0, 4.5), vec3<f32>(0.52), pool.beam.w),vec3<f32>(0.0),vec3<f32>(0.45));
        rgb += (reflectance + 0.004) * vec3<f32>(1.0, 0.57, 0.235) * power;
    }
    return vec4<f32>(rgb,src.a);
}
