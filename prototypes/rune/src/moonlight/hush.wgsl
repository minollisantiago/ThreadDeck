// Animate the two-ink silhouette by moving only the sampling coordinates.
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let t = u_rune.time + rune_param(0u);
    var p = in.uv * 256.0;
    let breath = sin(t * 1.6);
    let lift = 1.0 - smoothstep(135.0, 223.0, p.y);
    p.y += 2.25 * lift * breath;
    p.x += (p.x - 128.0) * 0.014 * breath * lift;

    let pivot = vec2f(126.0, 142.0);
    let head = 1.0 - smoothstep(122.0, 178.0, p.y);
    let turn = smoothstep(0.1, 0.96, sin(t * 0.67));
    let tilt = head * (-0.04 - 0.09 * turn + 0.016 * sin(t * 1.2));
    let c = cos(tilt);
    let s = sin(tilt);
    p = pivot + mat2x2f(c, -s, s, c) * (p - pivot);
    p.x += 3.8 * turn * head;

    // Follow the moth. Compress each eye to a curved line on a blink;
    // sampling just beyond its edge reveals the original white of the face.
    let eye = p - vec2f(select(88.0, 151.0, p.x > 120.0), 98.0);
    let gaze = vec2f(1.6 * sin(t * 0.67), 1.8 * sin(t * 0.92));
    p -= gaze * (1.0 - smoothstep(19.0, 26.0, length(eye)));
    let phase = fract(t / 10.0) * 10.0;
    let gap = min(abs(phase - 3.1), abs(phase - 8.7));
    let blink = 1.0 - smoothstep(0.035, 0.19, gap);
    let arc = p.y - 101.0 + eye.x * eye.x * 0.022;
    let lid = 98.0 + clamp(arc / (1.0 - 0.92 * blink), -21.0, 21.0);
    p.y = mix(p.y, lid, blink * (1.0 - smoothstep(21.0, 25.0, length(eye))));
    return rune_sample(p / 256.0);
}
