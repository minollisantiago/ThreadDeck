// The 512-unit cutout is anchored at the claws. Move the upper body and
// outer feathers independently, leaving both feet planted on the bark.
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let t = u_rune.time + rune_param(0u);
    var p = in.uv * 512.0;
    let chest = 1.0 - smoothstep(211.0, 386.0, p.y);
    let breath = sin(1.52 * t) + 0.16 * sin(3.04 * t);
    p.y += 3.2 * breath * chest;
    p.x += (p.x - 205.0) * 0.018 * breath * chest;
    let plume = smoothstep(322.0, 489.0, p.x) + (1.0 - smoothstep(28.0, 114.0, p.y));
    p.y += plume * (3.2 * sin(1.9 * t + 0.042 * p.x) + 1.6 * sin(3.1 * t + 0.081 * p.y));

    // Watch the nearer butterfly, cocking the head as it dips toward the leaves.
    let watch = smoothstep(-0.24, 0.98, sin(0.87 * t));
    let head = (1.0 - smoothstep(182.0, 289.0, p.y)) * (1.0 - smoothstep(181.0, 300.0, p.x));
    let tilt = (-0.044 - 0.13 * watch + 0.028 * sin(t * 0.69)) * head;
    let pivot = vec2f(154.0, 191.0);
    p = pivot + mat2x2f(cos(tilt), -sin(tilt), sin(tilt), cos(tilt)) * (p - pivot);
    p.x += head * (4.4 * watch - 3.8 * sin(t * 0.69));
    let color = rune_sample_srgb(p / 512.0);

    // Close from both sides of a curved lid, fading the blue halo with it.
    let phase = fract(t / 11.0) * 11.0;
    let gap = min(abs(phase - 3.24), abs(phase - 9.31));
    let blink = 1.0 - smoothstep(0.043, 0.24, gap);
    let eye = p - select(vec2f(83.0, 148.0), vec2f(159.0, 148.0), p.x > 117.0);
    let socket = 1.0 - smoothstep(33.0, 54.0, length(eye));
    let arc = eye.y + eye.x * select(-0.62, 0.51, p.x > 117.0) + eye.x * eye.x * 0.012;
    let lid = smoothstep(0.0, 2.2, abs(arc) + 2.5 - 31.0 * (1.0 - blink));
    let radiance = 1.0 + 0.1 * sin(1.82 * t) + 0.05 * watch;
    let eyes = mix(color.rgb * radiance, vec3f(0.012, 0.024, 0.081), lid * smoothstep(0.0, 0.42, blink));
    return rune_from_srgb(vec4f(mix(color.rgb, eyes, socket), color.a));
}
