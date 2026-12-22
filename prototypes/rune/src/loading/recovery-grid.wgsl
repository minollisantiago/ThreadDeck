// workspace.css .chat-state::before: 44px grid under a radial mask.
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4f {
    let area = vec2f(min(u_rune.size.x, 430.0), u_rune.size.y * 0.8);
    let offset = (in.uv - vec2f(0.5)) * u_rune.size;
    let cell = fract((offset + area * 0.5) / 44.0) * 44.0;
    let line = 1.0 - step(1.0, min(cell.x, cell.y));
    let mask = max(0.0, 1.0 - length(offset / max(area, vec2f(1.0))) / 0.495);
    let rule = vec3f(rune_param(0u), rune_param(1u), rune_param(2u));
    return rune_from_srgb(vec4f(rune_linear_to_srgb(rule), rune_param(3u) * 0.5 * line * mask));
}
