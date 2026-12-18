// Galaxy: two logarithmic arms seen at an angle, dust between them, stars in front.

fn hash(p: vec2f) -> f32 {
    return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453);
}

fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x), mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x), u.y);
}

fn clouds(p: vec2f) -> f32 {
    return noise(p) * 0.5 + noise(p * 2.1 + 7.0) * 0.3 + noise(p * 4.3 + 19.0) * 0.2;
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let res = piko.resolution;
    let p = (frag_coord - 0.5 * res) / res.y;
    let t = piko.time * piko_props.speed * 0.03;
    // Tilt the disc: turned a little, then squashed.
    let a = 0.42;
    var q = vec2f(p.x * cos(a) + p.y * sin(a), -p.x * sin(a) + p.y * cos(a));
    q.y *= 2.3;
    let r = length(q) + 1e-4;
    let angle = atan2(q.y, q.x);
    let spin = angle - log(r + 0.04) * 2.6 - t * 6.28318;
    let arm = pow(0.5 + 0.5 * cos(spin * 2.0), 2.2);
    let turned = vec2f(cos(-t * 6.28318) * q.x - sin(-t * 6.28318) * q.y, sin(-t * 6.28318) * q.x + cos(-t * 6.28318) * q.y);
    let dust = clouds(turned * 6.0 + vec2f(spin * 0.4, 3.0));
    let disc = exp(-r * 3.1);
    let light = disc * (0.16 + 1.25 * arm * (0.35 + dust));
    let core = exp(-r * 13.0) * 1.7 + exp(-r * 5.0) * 0.35;
    var color = vec3f(0.008, 0.01, 0.028);
    color += mix(vec3f(0.95, 0.55, 0.85), vec3f(0.32, 0.5, 1.0), smoothstep(0.05, 0.6, r)) * light;
    color += vec3f(1.0, 0.86, 0.66) * core;
    color *= 1.0 - 0.55 * smoothstep(0.5, 0.85, dust) * smoothstep(0.02, 0.12, r) * disc * (1.0 - arm);

    // Stars: one per cell at two depths, each with its own size and slow twinkle.
    for (var i = 0; i < 2; i++) {
        let scale = 34.0 + f32(i) * 40.0;
        let g = p * scale + f32(i) * 13.7;
        let cell = floor(g);
        let h = hash(cell);
        if h > 0.8 {
            let at = vec2f(hash(cell + 3.1), hash(cell + 8.3)) * 0.8 + 0.1;
            let d = length(fract(g) - at);
            let twinkle = 0.65 + 0.35 * sin(piko.time * piko_props.speed * (0.5 + h) + h * 90.0);
            color += mix(vec3f(0.75, 0.85, 1.0), vec3f(1.0, 0.85, 0.7), hash(cell + 5.0)) * smoothstep(0.09 * h, 0.0, d) * twinkle * (h - 0.72) * 3.2;
        }
    }
    return vec4f(color / (1.0 + color * 0.25), 1.0);
}
