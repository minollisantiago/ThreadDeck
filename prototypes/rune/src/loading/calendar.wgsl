// Port of src/plugins/calendar/loom.ts, including its dark glow / light ink blend.
fn color_at(i: u32) -> vec3f {
    return rune_linear_to_srgb(vec3f(rune_param(i), rune_param(i + 1u), rune_param(i + 2u)));
}
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4f {
    let uv = vec2f(in.uv.x, 1.0 - in.uv.y);
    let aspect = u_rune.size.x / max(u_rune.size.y, 1.0);
    let time = u_rune.time + rune_param(13u);
    let light = rune_param(12u);
    let ground = color_at(0u); let accent = color_at(4u); let mint = color_at(8u);
    let p = vec2f((uv.x - 0.69) * aspect, uv.y - 0.5);
    let gate = smoothstep(0.36, 0.58, uv.x) * (1.0 - smoothstep(0.90, 0.99, uv.x));
    let warp = 0.045 * sin(p.y * 8.0 + time * 0.55) + 0.021 * sin(p.y * 18.0 - time * 0.3);
    let threads = pow(1.0 - abs(sin((p.x + warp) * 150.0)), 8.0);
    let across = pow(1.0 - abs(sin((p.y + 0.02 * sin(p.x * 9.0 + time * 0.4)) * 116.0)), 9.0);
    let glint = pow(0.5 + 0.5 * sin(p.y * 12.0 - p.x * 7.0 + time * 1.1), 4.0);
    // Multiplication rather than pow(negative, 4) is defined on every WGSL backend.
    let y = p.y * 2.9;
    let envelope = exp(-(y * y * y * y)) * gate;
    let selected = exp(-abs(p.x + warp - sin(time * 0.65) * 0.17) / 0.0025);
    let strength = (threads * (0.06 + glint * 0.47) + selected * 0.5) * envelope;
    let glow = vec3f(1.0) - exp(-(accent * strength + mint * across * 0.085 * envelope) * 1.6);
    let dark = min(vec3f(1.0), ground + glow);
    let pale = mix(ground, accent, clamp(strength * 1.5 + across * 0.08 * envelope, 0.0, 0.78));
    // Match conversation-empty.css's linear mask without covering native text.
    // Calendar passes a zero-width mask and retains its original rendering.
    let start = rune_param(14u); let end = rune_param(15u);
    var mask = 1.0;
    if end > start { mask = clamp((uv.x - start) / (end - start), 0.0, 1.0); }
    return rune_from_srgb(vec4f(mix(ground, mix(dark, pale, light), mask), 1.0));
}
