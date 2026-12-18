// Glass bubbles: clear discs drifting over slow coloured light, each bending what is behind it and catching a rim.

fn glow(uv: vec2f, t: f32) -> vec3f {
    var c = vec3f(0.045, 0.06, 0.16);
    let a = vec2f(0.35 + 0.22 * sin(t * 0.31), 0.35 + 0.2 * cos(t * 0.27));
    let b = vec2f(1.25 + 0.25 * cos(t * 0.23), 0.3 + 0.22 * sin(t * 0.35));
    let d = vec2f(0.95 + 0.3 * sin(t * 0.19 + 2.0), 0.95 + 0.14 * cos(t * 0.29));
    c += vec3f(0.14, 0.38, 1.0) * exp(-dot(uv - a, uv - a) * 4.2);
    c += vec3f(0.58, 0.2, 0.98) * exp(-dot(uv - b, uv - b) * 3.8);
    c += vec3f(1.0, 0.4, 0.22) * exp(-dot(uv - d, uv - d) * 5.0);
    return c;
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let res = piko.resolution;
    let uv = frag_coord / res.y;
    let wide = res.x / res.y;
    let t = piko.time * piko_props.speed;
    var at = uv;
    var rim = 0.0;
    var shine = 0.0;
    var shade = 0.0;
    for (var i = 0; i < 11; i++) {
        let k = f32(i);
        let size = 0.055 + 0.105 * fract(k * 0.618 + 0.21);
        let rise = fract(k * 0.381 + t * (0.006 + 0.006 * fract(k * 0.73)));
        let c = vec2f(wide * fract(k * 0.7548 + 0.13) + 0.05 * sin(t * 0.16 + k * 2.0), (1.0 + 2.6 * size) * (1.0 - rise) - 0.3 * size);
        let v = uv - c;
        let r = length(v) / size;
        let soft = 1.5 / (size * res.y);
        let inside = 1.0 - smoothstep(1.0 - soft, 1.0 + soft, r);
        // The lens: hardly anything in the middle, a strong pull at the edge.
        at = mix(at, c + v * (1.0 - 0.75 * pow(min(r, 1.0), 5.0)), inside);
        let up = 0.5 - 0.5 * v.y / (size * max(r, 0.001));
        rim += inside * pow(min(r, 1.0), 16.0) * (0.12 + 0.75 * pow(up, 2.0));
        shine += inside * 0.05 * smoothstep(1.0, 0.0, length(v + vec2f(0.0, 0.45) * size) / size);
        shade += (1.0 - inside) * 0.32 * exp(-max(length(v - vec2f(0.0, 0.25 * size)) / size - 0.85, 0.0) * 7.0);
    }
    var color = glow(at, t) * (1.0 - min(shade, 0.45)) + vec3f(0.92, 0.96, 1.0) * (rim * 0.55 + shine);
    return vec4f(color / (1.0 + color * 0.22), 1.0);
}
