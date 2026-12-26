#import bevy_pbr::{
    mesh_view_bindings::{view, fog, lights},
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, visibility_range_dither},
    fog::exponential_fog,
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
#ifdef VISIBILITY_RANGE_DITHER
    visibility_range_dither(in.position, in.visibility_range_dither);
#endif
    var pbr = pbr_input_from_standard_material(in, is_front);
    pbr.material.base_color = alpha_discard(pbr.material, pbr.material.base_color);
    var lit = apply_pbr_lighting(pbr);

    // Subtle sunlit leaf/needle translucency when looking toward the directional light.
    if (lights.n_directional_lights > 0u && pbr.material.base_color.g > pbr.material.base_color.r) {
        let sun = lights.directional_lights[0];
        let back = pow(max(dot(-pbr.V, sun.direction_to_light), 0.0), 4.0);
        lit = vec4<f32>(lit.rgb * (vec3(1.0) + vec3(0.28,0.42,0.12) * back), lit.a);
    }

    // Match soil.wgsl and ridge.wgsl using exponential_fog directly to bypass
    // bevy_pbr::pbr_functions::apply_fog (broken on Adreno X1-45 Vulkan).
    let p = in.world_position.xyz;
    let dist = max(length(p - view.world_position) - 44.0, 0.0);
    let h_falloff = exp(-max(p.y - 2.0, 0.0) * 0.045);
    var f = fog;
    f.be.x = fog.be.x * (0.13 + 0.15 * h_falloff);

    var out: FragmentOutput;
    out.color = exponential_fog(f, lit, dist, vec3<f32>(0.0));
    return out;
}
