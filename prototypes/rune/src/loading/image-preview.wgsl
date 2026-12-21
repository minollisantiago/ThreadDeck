// workspace.css: 250% wide repeating background, 120% to -120% over 2.2s.
fn ease_in_out(x: f32) -> f32 {
    // CSS cubic-bezier(.42, 0, .58, 1): invert the x coordinate first.
    var t = x;
    for (var i = 0; i < 3; i++) {
        let error = t * (1.26 + t * (-0.78 + 0.52 * t)) - x;
        t -= error / (1.26 + t * (-1.56 + 1.56 * t));
    }
    return smoothstep(0.0, 1.0, t);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4f {
    let base = rune_linear_to_srgb(vec3f(rune_param(0u), rune_param(1u), rune_param(2u)));
    let highlight = rune_linear_to_srgb(vec3f(rune_param(4u), rune_param(5u), rune_param(6u)));
    let shift = mix(-1.8, 1.8, ease_in_out(fract(u_rune.time / 2.2))) * rune_param(8u);
    let tile = vec2f(fract((in.uv.x - shift) / 2.5), in.uv.y);
    // Project onto the CSS 100deg gradient line, including the box aspect ratio.
    let axis = vec2f(0.98480775, 0.17364818) * u_rune.size * vec2f(2.5, 1.0);
    let position = dot(tile, axis) / max(axis.x + axis.y, 0.001);
    let weight = max(0.0, 1.0 - abs(position - 0.45) / 0.2);
    return rune_from_srgb(vec4f(mix(base, highlight, weight), 1.0));
}
