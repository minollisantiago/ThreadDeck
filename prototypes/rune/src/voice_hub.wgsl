// Electron Signal Dock: 120 degree surface and a speaker-coloured ellipse
// centered below the card. This background does not need a frame clock.
@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4f {
    let uv = input.uv;
    let axis = vec2f(0.8660254, 0.5) * u_rune.size;
    let base = mix(vec3f(41.,42.,58.),vec3f(26.,26.,38.),dot(uv,axis)/(axis.x+axis.y));
    let glow = mix(vec3f(86.,157.,255.), vec3f(255.,113.,99.), rune_param(0u));
    let radius = length((uv-vec2f(0.45,1.2))/vec2f(0.55,1.2));
    let rgb = mix(base,glow,0.22*max(0.,1.-radius/1.01823));
    return rune_from_srgb(vec4f(rgb/255.,1.));
}
