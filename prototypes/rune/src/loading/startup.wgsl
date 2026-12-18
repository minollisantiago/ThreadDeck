// Port of electron/startup-loom.js. Rune UVs are top-down; WebGL was bottom-up.
fn color_at(i: u32) -> vec3f {
    return rune_linear_to_srgb(vec3f(rune_param(i), rune_param(i + 1u), rune_param(i + 2u)));
}
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4f {
    let uv = vec2f(in.uv.x, 1.0 - in.uv.y);
    let aspect = u_rune.size.x / max(u_rune.size.y, 1.0);
    let time = u_rune.time + rune_param(13u);
    let light = rune_param(12u);
    let ground = color_at(0u); let accent = color_at(4u); let muted = color_at(8u);
    // Slots 14..17: current pose at the last input event. Slots 18..21:
    // target mouse (bottom-up), target hold, and event time on the paused loom clock.
    let previous = vec3f(rune_param(14u), rune_param(15u), rune_param(16u));
    let desired = vec3f(rune_param(18u), rune_param(19u), rune_param(20u));
    let ease = 1.0 - exp(-7.0 * max(0.0, time - 18.0 - rune_param(21u)));
    let pointer = mix(previous, desired, ease);
    let hold = pointer.z;
    let p = (uv - 0.5) * vec2f(aspect, 1.0);
    let hand = (pointer.xy - 0.5) * vec2f(aspect, 1.0);
    let delta = p - hand;
    let influence = exp(-length(delta) * 3.0);
    var q = p - vec2f(0.28, 0.0) + delta * influence * (0.2 + hold * 0.55);
    let a = -0.28;
    q = mat2x2f(cos(a), -sin(a), sin(a), cos(a)) * q;
    let warp = 0.08 * sin(q.y * 4.0 + time * 0.3) + 0.035 * sin(q.y * 9.0 - time * 0.2);
    let weft = 0.06 * sin(q.x * 4.0 + time * 0.2);
    let threads = pow(1.0 - abs(sin((q.x + warp) * 115.0)), 6.0);
    let cross = pow(1.0 - abs(sin((q.y + weft) * 115.0)), 8.0);
    let shimmer = 0.5 + 0.5 * sin(q.y * 8.0 - q.x * 6.0 + time * 0.45);
    let center = smoothstep(0.08, 0.42, abs(p.x));
    let envelope = smoothstep(0.0, 0.13, uv.y) * (1.0 - smoothstep(0.85, 1.0, uv.y));
    let weight = (0.35 + 0.65 * center) * envelope;
    let thread_light = threads * (0.16 + shimmer * 0.3) * weight;
    let cross_light = cross * 0.11 * weight;
    let selected = exp(-abs(q.x + warp - 0.12) * 700.0) * (0.32 + hold * 0.5) * weight;
    var color = mix(ground, accent, clamp(thread_light + selected, 0.0, 0.85));
    color = mix(color, muted, cross_light * (1.0 - light * 0.25));
    return rune_from_srgb(vec4f(color, 1.0));
}
