// Redraw only the interiors of Hush's eyes from favicon.svg, in its 128-unit space.
fn eyes(uv: vec2f, source: vec4f, time: f32) -> vec4f {
    let previous = vec2f(rune_param(2u), rune_param(3u));
    let desired = vec2f(rune_param(6u), rune_param(7u));
    let gaze = mix(previous, desired, 1.0 - exp(-rune_param(10u) * max(0.0, time - rune_param(9u))));
    let side = select(-1.0, 1.0, uv.x < 0.5);
    let eye = uv * 128.0 - vec2f(64.0 - side * 21.15, 75.3);
    let pupil = eye - vec2f(side * 2.35, -1.88) - gaze;
    let aa = 64.0 / u_rune.pixel_size.x;
    var color = mix(vec3f(255, 248, 210), vec3f(255, 200, 121), 0.5 + eye.y / 36.66);
    color = mix(vec3f(37, 21, 51), color, smoothstep(9.78 - aa, 9.78 + aa, length(pupil)));
    let glint = length(pupil - vec2f(side * 3.29, -4.7));
    color = mix(vec3f(255, 245, 221), color, smoothstep(3.1 - aa, 3.1 + aa, glint));
    return mix(rune_from_srgb(vec4f(color / 255.0, 1.0)), source, smoothstep(16.0, 18.0, length(eye)));
}

// Electron's 2.5s vertical scan over the full-colour mark.
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4f {
    let source = rune_sample(in.uv);
    if (rune_param(1u) > 0.5) { return source * 0.8; }
    let time = u_rune.time + rune_param(0u);
    let shift = mix(-3.0, 78.0, fract(time / 2.5));
    let y = (in.uv.y * 32.0 + 40.0 - shift) / 40.0;
    var mask = 0.0;
    if (y >= 0.0 && y <= 1.0) {
        mask = select(mix(0.15, 1.0, (y - 0.45) / 0.4), mix(0.0, 0.15, y / 0.45), y < 0.45);
        if (y > 0.85) { mask = 1.0 - (y - 0.85) / 0.15; }
    }
    return eyes(in.uv, source, time) * (0.8 + mask * 0.2);
}
