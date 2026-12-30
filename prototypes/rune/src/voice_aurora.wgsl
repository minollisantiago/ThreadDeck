// Gallery W2: sixteen tapered violet / rose / cyan ribbons, real mic amplitude.
@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4f {
    let x = input.uv.x;
    let y = (input.uv.y - 0.5) * 44.0;
    let a = 6.283185 * x;
    let edge = sqrt(max(0.0, sin(3.141593 * x)));
    // Run at display cadence even when no fresh meter packet has arrived.
    let running = rune_param(5u);
    let dt = max(0.0, u_rune.time - rune_param(4u)) * running;
    let phase = (rune_param(1u) + dt) * 1.5707963;
    let amplitude = mix(rune_param(0u), rune_param(3u), exp(-dt/0.055)*running);
    var opacity = 0.0;
    var glow = 0.0;
    let aa = fwidth(y)*0.5;
    for (var j = 0; j < 16; j++) {
        let s = f32(j) / 15.0;
        let value = edge * amplitude * (14.0*sin(a*2.0-phase*2.0+s*2.3)+7.0*cos(a*4.0+phase+s*3.3));
        let outer = j==0||j==15;
        let weight = select(0.22,0.96,outer);
        let d=abs(y-value);
        let stroke = weight*(1.0-smoothstep(0.58-aa,0.58+aa,d));
        opacity += (1.0-opacity)*stroke;
        if outer { glow += 0.17*exp(-d*d/12.5); }
    }
    let color = mix(mix(vec3f(0.47,0.48,1.0),vec3f(0.96,0.56,0.92),min(1.0,x*2.0)),vec3f(0.53,0.95,0.98),max(0.0,x*2.0-1.0));
    let alpha = opacity + (1.0-opacity)*glow;
    let tint = mix(vec3f(0.67,0.46,1.0),color,opacity/max(alpha,0.0001));
    return rune_from_srgb(vec4f(tint*rune_param(2u),alpha));
}
