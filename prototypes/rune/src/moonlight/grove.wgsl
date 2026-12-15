// All positions are in the 2:1 painting, independent of pane size and DPI.
fn glow(v: vec2f, radius: f32) -> f32 {
    return exp2(-dot(v, v) / (radius * radius));
}

// A few slow points of light. The entire scene shares a single moon tint.
fn motes(p: vec2f, t: f32) -> f32 {
    let uv = p / 176.0 + vec2f(0.014, 0.038) * t;
    let seed = dot(floor(uv), vec2f(73.53, 41.347));
    let n = fract(sin(seed) * 1319.76);
    let drift = vec2f(sin(seed + t * 0.73), cos(2.3 * seed + t * 0.46));
    let q = fract(uv) - 0.5 + 0.27 * drift;
    let pulse = smoothstep(-0.32, 0.96, sin(n * 72.0 + t * (0.48 + n * 0.4)));
    return pulse * (glow(q, 0.005 + 0.005 * n) * 0.76 + 0.10 * glow(q, 0.033));
}

fn moth(q: vec2f, t: f32) -> f32 {
    let wing = vec2f(abs(q.x) / (0.8 + 0.38 * sin(t * 12.0)), q.y);
    let upper = vec2f(wing.x - 5.0, wing.y + 0.93 * wing.x) * vec2f(0.61, 1.0);
    let lower = vec2f(wing.x - 3.6, wing.y - 0.52 * wing.x) * vec2f(0.84, 1.0);
    let dust = 0.26 * glow(q, 12.0) + 0.09 * glow(q, 32.0);
    let silhouette = glow(upper, 3.1) + glow(lower, 2.5) + glow(q, 2.0);
    return dust + silhouette;
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let t = u_rune.time + rune_param(0u);
    let extent = u_rune.size / max(u_rune.size.x / 2000.0, u_rune.size.y / 1000.0);
    let p = (in.uv - 0.5) * extent + vec2f(1000.0, 500.0);
    // Ripple only the moon's reflection between the banks.
    let lake = smoothstep(665.0, 692.0, p.y) * smoothstep(720.0, 817.0, p.x)
        * (1.0 - smoothstep(876.0, 927.0, p.x));
    let ripple = sin(0.24 * p.y + 0.021 * p.x + t * 1.2) + 0.5 * sin(0.38 * p.y - t * 1.67);
    let shift = vec2f(2.2, 0.62) * ripple * lake;
    let base = rune_sample_srgb(clamp(in.uv + shift / extent, vec2f(0.0), vec2f(1.0)));
    let visitor = vec2f(977.0 + 38.0 * sin(t * 0.67), 603.0 + 27.0 * sin(t * 0.92) + 5.0 * sin(t * 2.4));
    let light = motes(p, t) + moth(p - visitor, t);
    let rgb = base.rgb * (1.0 + 0.042 * ripple * lake) + vec3f(0.74, 0.91, 1.0) * light;
    return rune_from_srgb(vec4f(rgb, base.a));
}
