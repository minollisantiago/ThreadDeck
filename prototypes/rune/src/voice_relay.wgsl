// Relay: two independent audio envelopes, mirrored at the output edge.
fn strand(x: f32, y: f32, aa: f32, level: f32, t: f32) -> f32 {
    let center = mix(0.15, 0.85, smoothstep(0.0, 2.8, t));
    let d = (x-center)/0.24;
    let gain = (0.22+0.78*exp(-d*d))*(0.15+0.85*sqrt(max(0.0,sin(3.141593*x))));
    let phase = t*5.9;
    var alpha = 0.0;
    for(var j=0; j<15; j++) {
        let s = f32(j)/14.0;
        let curve = 0.72*sin(12.56637*x-phase+2.3*s)+0.32*cos(25.13274*x+phase*0.45+3.3*s);
        let dist = abs(y - (1.0+29.0*level)*gain*curve);
        let outer = j==0 || j==14;
        let stroke = select(0.20,0.95,outer)*(1.0-smoothstep(0.55-aa,0.55+aa,dist));
        alpha += (1.0-alpha)*stroke;
        if outer { alpha += (1.0-alpha)*0.18*exp(-dist*dist/12.5); }
    }
    return alpha*(0.12+0.88*smoothstep(0.0,0.33,level));
}
@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4f {
    let x = input.uv.x;
    let y = (input.uv.y-0.5)*64.0;
    let aa = fwidth(y)*0.5;
    let dt = clamp(u_rune.time-rune_param(5u),0.0,0.04)*rune_param(6u);
    let mic = strand(x,y,aa,rune_param(0u),rune_param(3u)+dt);
    let speaker = strand(1.0-x,y,aa,rune_param(1u),rune_param(4u)+dt);
    let blue = mix(mix(vec3f(0.47,0.44,1.0),vec3f(0.75,0.97,1.0),min(1.0,x*2.0)),vec3f(0.26,0.86,1.0),max(0.0,x*2.0-1.0));
    let coral = mix(mix(vec3f(1.0,0.45,0.71),vec3f(1.0,0.84,0.53),min(1.0,x*2.0)),vec3f(1.0,0.50,0.37),max(0.0,x*2.0-1.0));
    let rgb = mix(blue,coral,speaker/max(0.0001,mic+speaker));
    let glow = mix(vec3f(0.34,0.62,1.0),vec3f(1.0,0.44,0.39),rune_param(2u));
    let background = mix(vec3f(0.133,0.133,0.188),glow,0.2*input.uv.y*sin(3.141593*x));
    return rune_from_srgb(vec4f(mix(background,rgb,mic+(1.0-mic)*speaker),1.0));
}
