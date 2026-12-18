// Spell: a circle of turning rings and letters of no language, sparks rising through it. Anime style.

fn hash(p: vec2f) -> f32 {
    let q = fract(p * vec2f(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * (r.x * 7.13 + r.y));
}

fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x), mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x), u.y);
}

fn fbm(p: vec2f) -> f32 {
    return noise(p) * 0.5 + noise(p * 2.03 + 17.0) * 0.25 + noise(p * 4.1 + 5.0) * 0.125 + noise(p * 8.3 + 31.0) * 0.0625;
}

fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 {
    let ab = b - a;
    return length(p - a - ab * clamp(dot(p - a, ab) / dot(ab, ab), 0.0, 1.0));
}

fn turn(p: vec2f, a: f32) -> vec2f {
    return vec2f(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a));
}

fn screen_point(frag_coord: vec2f) -> vec2f {
    let res = piko.resolution;
    return vec2f(frag_coord.x - 0.5 * res.x, 0.5 * res.y - frag_coord.y) / res.y;
}

fn ring(r: f32, at: f32, w: f32) -> f32 {
    return exp(-pow((r - at) / w, 2.0)) + 0.22 * exp(-abs(r - at) / (w * 7.0));
}

fn line(d: f32, w: f32) -> f32 {
    return exp(-pow(d / w, 2.0)) + 0.18 * exp(-abs(d) / (w * 7.0));
}

// A regular star polygon: the distance to the nearest of its sides.
fn star(p: vec2f, n: f32, r: f32, skip: f32) -> f32 {
    var d = 9.0;
    for (var i = 0; i < 8; i++) {
        let k = f32(i);
        if k < n {
            let a = 6.2831853 * k / n;
            let b = 6.2831853 * (k + skip) / n;
            d = min(d, seg(p, r * vec2f(cos(a), sin(a)), r * vec2f(cos(b), sin(b))));
        }
    }
    return d;
}

// One made-up letter in a unit cell.
fn letter(p: vec2f, h: f32) -> f32 {
    let g = floor(h * 64.0);
    var d = 1.0;
    let b = vec4f(fract(h * 3.7), fract(h * 7.3), fract(h * 13.1), fract(h * 23.9));
    d = min(d, seg(p, vec2f(-0.25 + 0.5 * step(0.5, b.x), -0.36), vec2f(-0.25 + 0.5 * step(0.5, b.y), 0.36)));
    if b.z > 0.35 { d = min(d, seg(p, vec2f(-0.27, 0.36 - 0.4 * step(0.6, b.w)), vec2f(0.27, 0.34 - 0.3 * b.x))); }
    if b.w > 0.4 { d = min(d, seg(p, vec2f(-0.2, -0.1), vec2f(0.25, -0.36 + 0.36 * step(0.5, b.z)))); }
    if b.y > 0.62 { d = min(d, abs(length(p - vec2f(0.12, 0.05)) - 0.14)); }
    return d;
}

fn letters(p: vec2f, r0: f32, r1: f32, n: f32, spin: f32, seed: f32) -> f32 {
    let r = length(p);
    let u = (atan2(p.y, p.x) + spin) / 6.2831853 * n;
    let cell = floor(u);
    let mid = (r0 + r1) * 0.5;
    let tall = r1 - r0;
    let q = vec2f((fract(u) - 0.5) * 6.2831853 * mid / n, r - mid) / tall;
    if abs(q.y) > 0.5 || abs(q.x) > 0.5 { return 0.0; }
    return exp(-pow(letter(q, hash(vec2f((cell + n * 4.0) % n, seed))) / 0.052, 2.0));
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let p = screen_point(frag_coord);
    let t = piko.time * piko_props.speed;
    let beat = 0.82 + 0.18 * sin(t * 1.4);
    var c = mix(vec3f(0.012, 0.01, 0.05), vec3f(0.06, 0.025, 0.14), exp(-dot(p, p) * 3.0));
    let fog = fbm(p * 3.0 + vec2f(t * 0.05, -t * 0.09));
    c += vec3f(0.25, 0.1, 0.5) * pow(fog, 2.0) * 0.9 * exp(-length(p) * 1.2);
    // Rays from behind.
    let a = atan2(p.y, p.x);
    let rays = pow(noise(vec2f(a * 5.0 + t * 0.12, 2.0)) * noise(vec2f(a * 11.0 - t * 0.2, 7.0)), 1.6);
    c += vec3f(0.4, 0.3, 1.0) * rays * 1.5 * exp(-length(p) * 2.6) * beat;

    let r = length(p);
    var g = 0.0;
    g += ring(r, 0.43, 0.0017) + ring(r, 0.42, 0.0008) + ring(r, 0.355, 0.0012);
    g += letters(p, 0.366, 0.409, 40.0, t * 0.11, 1.0) * 1.1;
    g += line(star(turn(p, t * 0.07), 6.0, 0.355, 2.0), 0.0014) * 0.9;
    g += ring(r, 0.2049, 0.0014) + ring(r, 0.162, 0.0009);
    g += letters(p, 0.168, 0.199, 22.0, -t * 0.2, 2.0);
    // Six small seals on the corners.
    for (var i = 0; i < 6; i++) {
        let b = 6.2831853 * f32(i) / 6.0 - t * 0.07;
        let q = p - 0.355 * vec2f(cos(b), sin(b));
        let s = length(q);
        if s < 0.12 {
            let flare = 0.6 + 0.4 * sin(t * 2.0 + f32(i) * 1.047);
            g = g * smoothstep(0.034, 0.038, s) + ring(s, 0.038, 0.0012) + ring(s, 0.029, 0.0007) + line(star(turn(q, t * 0.6 + f32(i)), 3.0, 0.029, 1.0), 0.001) * flare;
            g += 0.35 * exp(-s * 55.0) * flare;
        }
    }
    var inner = line(star(turn(p, -t * 0.25), 8.0, 0.162, 3.0), 0.0011) * 0.8 + ring(r, 0.088, 0.0013) + ring(r, 0.06, 0.0008);
    inner += line(star(turn(p, t * 0.5), 4.0, 0.088, 1.0), 0.0011) + line(star(turn(p, t * 0.5 + 0.785), 4.0, 0.088, 1.0), 0.0011);
    g += inner;
    // Light runs round the outer ring.
    let sweep = pow(0.5 + 0.5 * cos(a - t * 0.9), 24.0) + pow(0.5 + 0.5 * cos(a - t * 0.9 + 3.1416), 24.0);
    g += sweep * (ring(r, 0.43, 0.004) + ring(r, 0.355, 0.003)) * 1.4;
    let hue = mix(vec3f(0.36, 0.62, 1.0), vec3f(0.96, 0.42, 1.0), smoothstep(-0.4, 0.4, p.y + 0.2 * sin(t * 0.3)));
    c += hue * g * beat * 0.95 + vec3f(1.0) * pow(min(g, 1.6), 3.0) * 0.17;
    c += hue * (exp(-r * 9.0) * 0.55 + exp(-r * 34.0) * 1.1) * beat;
    // Sparks going up.
    for (var i = 0; i < 4; i++) {
        let k = f32(i);
        let s = 9.0 + 6.0 * k;
        let q = (p + vec2f(0.03 * sin(t * 0.6 + p.y * 6.0 + k), -t * (0.05 + 0.02 * k))) * s + k * 9.0;
        let cell = floor(q);
        let h = hash(cell + k * 3.0);
        if h > 0.62 {
            let d = length((fract(q) - 0.5 - 0.3 * vec2f(sin(h * 70.0), cos(h * 41.0))) * vec2f(1.0, 0.72));
            c += hue * smoothstep(0.1, 0.0, d) * (0.5 + 0.5 * sin(t * 3.0 + h * 60.0)) * 1.1 + vec3f(0.8) * smoothstep(0.035, 0.0, d) * (0.5 + 0.5 * sin(t * 3.0 + h * 60.0));
        }
    }
    return vec4f(c / (1.0 + c * 0.22), 1.0);
}
