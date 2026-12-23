// Gallery W2: sixteen tapered violet / rose / cyan ribbons, real mic amplitude.
@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4f {
    let x = input.uv.x;
    let y = (input.uv.y - 0.5) * 44.0;
    let a = 6.283185 * x;
    let edge = sqrt(max(0.0, sin(3.141593 * x)));
    // Interpolate between the recorder's 100ms samples on the GPU. Never
    // advance through a pause, a stalled device, or reduced motion.
    let dt = clamp(u_rune.time - rune_param(4u), 0.0, 0.1) * rune_param(5u);
    let phase = (rune_param(1u) + dt) * 1.5707963;
    let amplitude = mix(rune_param(0u),rune_param(3u),(1.0-smoothstep(0.0,0.1,dt))*rune_param(5u));
    var opacity = 0.0;
    for (var j = 0; j < 16; j++) {
        let s = f32(j) / 15.0;
        let value = edge * amplitude * (14.0*sin(a*2.0-phase*2.0+s*2.3)+7.0*cos(a*4.0+phase+s*3.3));
        let weight = select(0.22,0.96,j==0||j==15);
        let d=abs(y-value);
        opacity += weight * (1.0-smoothstep(0.0,1.16,d)+0.14*exp(-d*0.48)*amplitude);
    }
    let color = mix(mix(vec3f(0.47,0.48,1.0),vec3f(0.96,0.56,0.92),min(1.0,x*2.0)),vec3f(0.53,0.95,0.98),max(0.0,x*2.0-1.0));
    return rune_from_srgb(vec4f(color*rune_param(2u),clamp(opacity,0.0,1.0)));
}
