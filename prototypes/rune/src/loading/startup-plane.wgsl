// Static 44px drafting grid and soft accent pool from electron/startup.css.
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4f {
    let p = in.uv * u_rune.size;
    let cell = fract(p / 44.0) * 44.0;
    let grid = max(1.0 - step(1.0, cell.x), 1.0 - step(1.0, cell.y));
    let envelope = smoothstep(0.0, 0.18, in.uv.y) * (1.0 - smoothstep(0.6, 1.0, in.uv.y));
    let delta = (in.uv - vec2f(0.5, 0.34)) * vec2f(2.0, 3.0);
    let glow = max(0.0, 1.0 - length(delta) / 0.96) * 0.075;
    let accent = vec3f(rune_param(0u), rune_param(1u), rune_param(2u));
    let rule = vec3f(rune_param(4u), rune_param(5u), rune_param(6u));
    let alpha = (grid * 0.03 + glow) * envelope;
    return rune_from_srgb(vec4f(mix(rune_linear_to_srgb(rule), rune_linear_to_srgb(accent), glow / max(grid * 0.03 + glow, 0.0001)), alpha));
}
