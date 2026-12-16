// Electron's 2.5s vertical scan mask over the original 22% brand silhouette.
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
    return source * (0.22 + mask * 0.78);
}
