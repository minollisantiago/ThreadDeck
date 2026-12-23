// Four-second synthetic speech envelope shared by the five visual studies.
fn level(x: f32, phase: f32) -> f32 {
    let a = 6.283185*x+phase;
    return (0.18+0.82*pow(abs(sin(3.0*a+0.6*sin(2.0*a))),1.5))*(0.68+0.32*cos(7.0*a));
}

@fragment
fn fs_main(input: RuneShaderIn) -> @location(0) vec4f {
    let kind = i32(rune_param(0u));
    let phase = u_rune.time*1.5707963*rune_param(1u);
    let px = input.uv.x*u_rune.size.x;
    let x = input.uv.x;
    let y = (input.uv.y-0.5)*44.0;
    let a = 6.283185*x;
    let edge = sqrt(max(0.0,sin(3.141593*x)));
    var left = vec3f(0.98,0.39,0.56);
    var middle = vec3f(1.0,0.81,0.72);
    var right = vec3f(1.0,0.47,0.62);
    var opacity = 0.0;
    if kind == 1 || kind == 3 {
        let pitch = select(6.0,8.0,kind==3);
        let center = (floor(px/pitch)+0.5)*pitch;
        let power = level(center/u_rune.size.x,phase)*(0.76+0.24*cos(center*7.1-phase*6.0));
        let dx = abs(px-center);
        if kind == 1 {
            opacity = 1.0-smoothstep(1.3,2.35,length(vec2f(dx,max(0.0,abs(y)-20.0*power))));
        } else {
            left=vec3f(1.0,0.75,0.55); middle=vec3f(1.0,0.47,0.59); right=vec3f(0.68,0.56,1.0);
            let high = round(power*10.0)+1.0;
            let cell = (19.5-y)/4.0;
            if cell > -0.5 && cell < high+0.5 && dx < 2.7 && abs(cell-round(cell)) < select(0.35,0.16,cell>high-0.5) {
                opacity=0.65+0.35*cell/high;
            }
        }
    } else {
        var count = 4;
        if kind==2 {
            count=16; left=vec3f(0.47,0.48,1.0); middle=vec3f(0.96,0.56,0.92); right=vec3f(0.53,0.95,0.98);
        } else if kind==4 {
            count=7; left=vec3f(0.51,0.89,0.87); middle=vec3f(0.79,0.70,1.0); right=vec3f(1.0,0.53,0.68);
        }
        for (var j=0; j<count; j++) {
            let s=f32(j)/f32(count-1);
            var value=0.0;
            var weight=1.0;
            if kind==2 {
                value=edge*(14.0*sin(a*2.0-phase*2.0+s*2.3)+7.0*cos(a*4.0+phase+s*3.3));
                weight=select(0.22,0.96,j==0||j==15);
            } else if kind==4 {
                value=edge*(12.0*sin(a*4.0+phase*3.0+s*4.0)+9.0*sin(a*2.0-phase+s*1.5));
                weight=0.42+0.55*s;
            } else {
                value=level(x,phase)*19.0*(sin(a*18.0+phase*8.0+s*1.2)+0.24*sin(a*48.0-phase*9.0));
                weight=select(0.17,1.0,j==0);
            }
            let d=abs(y-value);
            let halo=select(0.22*exp(-d*0.48),0.0,kind==4);
            opacity+=weight*(1.0-smoothstep(0.0,select(1.2,2.1,kind==5),d)+halo);
        }
    }
    let color=mix(mix(left,middle,min(1.0,x*2.0)),right,max(0.0,x*2.0-1.0));
    return rune_from_srgb(vec4f(color,clamp(opacity,0.0,1.0)));
}
