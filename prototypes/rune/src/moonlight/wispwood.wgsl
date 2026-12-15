// World units are the same as the painted 2000 x 1000 clearing and owl perch.
fn halo(p: vec2f, radius: f32) -> f32 {
    return exp2(-dot(p, p) / (radius * radius));
}

fn hash(cell: vec2f) -> f32 {
    // Adjacent fog cells must get identical values for their shared corners,
    // even when a driver reassociates floating-point shader expressions.
    let id = bitcast<vec2u>(vec2i(cell));
    var h = (id.x * 0x9e3779b9u) ^ (id.y * 0x85ebca6bu);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return f32(h >> 8u) / 16777216.0;
}

// Interpolated banks of fog move across, rather than with, the branches.
fn vapor(uv: vec2f) -> f32 {
    let cell = floor(uv);
    let f = smoothstep(vec2f(0.0), vec2f(1.0), fract(uv));
    let low = mix(hash(cell), hash(cell + vec2f(1.0, 0.0)), f.x);
    let high = mix(hash(cell + vec2f(0.0, 1.0)), hash(cell + vec2f(1.0)), f.x);
    return mix(low, high, f.y);
}

fn mist(p: vec2f, t: f32) -> f32 {
    let q = p / vec2f(194.0, 46.0) - vec2f(0.093, 0.023) * t;
    let curl = vapor(q + vec2f(0.0, 0.53 * sin(q.x * 2.7)));
    let veil = vapor(q * 2.3 + vec2f(0.16 * t, curl * 1.6));
    let bank = halo((p - vec2f(940.0, 813.0)) * vec2f(0.23, 1.0), 145.0);
    return bank * smoothstep(0.22, 1.02, curl * 0.67 + veil * 0.52);
}

// Two depths of airborne seeds. The stem and soft bloom fit inside each cell
// so the moving grid can wrap without popping at the edges.
fn wisps(uv: vec2f, t: f32) -> f32 {
    let n = hash(floor(uv));
    let phase = n * 83.0;
    let drift = vec2f(sin(phase + 0.66 * t), cos(phase * 4.0 + 0.47 * t));
    let q = fract(uv) - 0.5 + drift * 0.28;
    let pulse = smoothstep(-0.66, 0.88, sin(phase + t * (0.48 + n * 0.6)));
    let trail = vec2f(q.x - 0.34 * q.y + 3.2 * q.y * q.y * drift.x, (q.y - 0.026) * 0.23);
    let core = halo(q, 0.006 + n * 0.009) + 0.13 * halo(q, 0.059);
    return pulse * (core + 0.49 * smoothstep(0.69, 0.92, n) * halo(trail, 0.009));
}

fn butterfly(p: vec2f, t: f32) -> f32 {
    let roll = 0.42 * sin(t * 1.52);
    let q = mat2x2f(cos(roll), -sin(roll), sin(roll), cos(roll)) * p;
    let wing = vec2f(abs(q.x) / (0.74 + 0.47 * sin(13.0 * t)), q.y);
    let upper = vec2f(0.53 * (wing.x - 6.8), wing.y + 0.91 * wing.x);
    let lower = vec2f(0.77 * (wing.x - 5.0), wing.y - 0.43 * wing.x);
    let wings = halo(upper, 3.6) + halo(lower, 3.2) + halo(q * vec2f(1.0, 0.48), 1.6);
    return 1.9 * wings + 0.44 * halo(q, 14.0) + 0.13 * halo(q, 38.0);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let t = u_rune.time + rune_param(0u);
    let extent = u_rune.size / max(u_rune.size.x / 2000.0, u_rune.size.y / 1000.0);
    let p = (in.uv - 0.5) * extent + vec2f(1000.0, 500.0);
    let wind = sin(p.x * 0.022 + t * 1.17) + 0.42 * sin(p.y * 0.064 + t * 2.06);
    let plants = halo(p - vec2f(704.0, 684.0), 160.0) + halo(p - vec2f(901.0, 588.0), 69.0)
        + halo(p - vec2f(1330.0, 836.0), 135.0) + halo(p - vec2f(1452.0, 592.0), 115.0);
    let shift = vec2f(2.3, 0.95) * plants * wind;
    let base = rune_sample_srgb(clamp(in.uv + shift / extent, vec2f(0.0), vec2f(1.0)));
    let shimmer = sin(1.63 * t + 0.031 * p.x + 0.014 * p.y);
    let leaves = smoothstep(0.35, 0.94, base.g) * smoothstep(490.0, 593.0, p.y);
    var rgb = base.rgb * (1.0 + leaves * (0.07 + 0.21 * shimmer));
    rgb += vec3f(0.11, 0.33, 0.42) * mist(p, t);
    let far = wisps(p / 102.0 + vec2f(0.024, 0.069) * t, t);
    let near = wisps(p / 192.0 + vec2f(0.036, 0.095) * t, t * 1.3);
    let clearing = halo(p - vec2f(982.0, 540.0), 546.0);
    let visitor = vec2f(838.0 + 79.0 * sin(t * 0.69), 455.0 + 58.0 * sin(t * 0.87) + 8.0 * sin(t * 2.5));
    let flier = vec2f(700.0 + 49.0 * sin(t * 0.89), 608.0 + 28.0 * cos(t * 1.46));
    let light = butterfly(p - visitor, t) + butterfly((p - flier) * 1.52, t * 1.23 + 1.7);
    rgb += vec3f(0.69, 0.90, 1.0) * (light + clearing * (0.75 * far + near));
    return rune_from_srgb(vec4f(rgb, base.a));
}
