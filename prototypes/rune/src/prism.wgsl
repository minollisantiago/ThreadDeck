// P2: fixed peaks, played gradient and a small media-clock-driven lift.
@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4f {
    let span = max(1.0, u_rune.size.x - 6.0);
    let pos = input.uv * vec2f(span + 6.0, 32.0) - vec2f(3.0,16.0);
    let count = clamp(floor(span / 4.8), 6.0, 56.0);
    let i = clamp(floor(pos.x / span * count), 0.0, count-1.0);
    let center = (i + 0.5) / count * span;
    let duration = rune_param(1u);
    let speed = rune_param(3u);
    let time = rune_param(0u) + clamp(u_rune.time-rune_param(2u),0.0,0.3)*speed;
    let cursor = select(0.0, clamp(time/max(duration,0.001),0.0,1.0)*span, duration>0.0);
    let delta = center-cursor;
    let pulse = sin(time*8.0+i);
    let skeleton = rune_param(6u)>0.0;
    let lift = select(0.0,exp(-delta*delta/125.0)*(2.0+3.0*pulse*pulse),speed>0.0 && !skeleton);
    var peak = 0.0;
    if skeleton {
        peak = rune_param(8u+u32(i));
    } else {
        for (var k=u32(i*56.0/count); k<u32((i+1.0)*56.0/count); k++) {
            peak = max(peak,rune_param(8u+min(k,55u)));
        }
    }
    let h = min(15.0,1.4+peak*(9.0+lift));
    let d = length(vec2f(pos.x-center,max(0.0,abs(pos.y)-h+1.45)));
    var alpha = 1.0-smoothstep(0.95,1.95,d);
    let u = center/max(cursor,1.0);
    var tint = mix(vec3f(0.55,0.92,1.0),vec3f(0.70,0.55,1.0),min(1.0,u/0.42));
    tint = mix(tint,vec3f(1.0,0.51,0.71),clamp((u-0.42)/0.4,0.0,1.0));
    tint = mix(tint,vec3f(1.0,0.82,0.86),clamp((u-0.82)/0.18,0.0,1.0));
    let light = rune_param(4u);
    var color = select(select(vec3f(0.52,0.51,0.56),vec3f(0.74,0.71,0.79),light<1.0),tint,delta<=0.0);
    if duration>0.0 && (cursor>0.0 || rune_param(5u)>0.0) {
        let dx = pos.x-cursor;
        let line = length(vec2f(dx,pos.y-clamp(pos.y,-12.0,13.0)));
        let dot = length(vec2f(dx,pos.y+12.0));
        let glow = 0.48*exp(-line*line/20.0);
        let needle = max(1.0-smoothstep(0.5,1.5,line),1.0-smoothstep(1.9,2.9,dot));
        color = mix(color,vec3f(1.0,0.50,0.68),select(1.0,glow,alpha>0.0));
        color = mix(color,select(vec3f(1.0,0.69,0.78),vec3f(1.0,0.94,0.95),dot<2.4),needle);
        alpha = max(alpha,max(glow,needle));
    }
    return rune_from_srgb(vec4f(color*light,alpha));
}
