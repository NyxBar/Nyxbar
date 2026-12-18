// Starfall: a comet over the clouds and somebody watching from the hill. Anime style.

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

fn fill(d: f32) -> f32 {
    return clamp(0.5 - d * piko.resolution.y / 1.3, 0.0, 1.0);
}

fn box(p: vec2f, half: vec2f) -> f32 {
    let d = abs(p) - half;
    return length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0);
}

fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 {
    let ab = b - a;
    return length(p - a - ab * clamp(dot(p - a, ab) / dot(ab, ab), 0.0, 1.0));
}

fn turn(p: vec2f, a: f32) -> vec2f {
    return vec2f(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a));
}

fn stars(p: vec2f, scale: f32, rare: f32, t: f32) -> f32 {
    let g = p * scale;
    let c = floor(g);
    let h = hash(c + 4.7);
    let at = vec2f(hash(c + 1.1), hash(c + 7.3)) * 0.8 + 0.1;
    let d = length(fract(g) - at);
    return step(rare, h) * smoothstep(0.1 * h, 0.0, d) * (0.6 + 0.4 * sin(t * (0.6 + h * 2.0) + h * 80.0));
}

fn blades(p: vec2f, base: f32, tall: f32, dense: f32, t: f32, seed: f32) -> f32 {
    if p.y < base - 0.003 { return 1.0; }
    if p.y > base + tall { return 0.0; }
    var a = fill(p.y - base);
    for (var k = -1; k <= 1; k++) {
        let wind = (sin(p.x * 3.0 + t * 1.3 + seed) + 0.5 * sin(p.x * 7.0 - t * 2.1)) * 0.35 + 0.25;
        let up = clamp((p.y - base) / tall, 0.0, 1.2);
        let x = (p.x - wind * tall * up * up) * dense;
        let c = floor(x) + f32(k);
        let h = hash(vec2f(c, seed));
        let top = tall * (0.45 + 0.55 * h);
        let dx = abs(x - c - 0.5 - (h - 0.5) * 0.7) / dense;
        a = max(a, fill(dx - 0.42 / dense * clamp(1.0 - (p.y - base) / top, 0.0, 1.0)) * step(p.y, base + top));
    }
    return a;
}

fn screen_point(frag_coord: vec2f) -> vec2f {
    let res = piko.resolution;
    return vec2f(frag_coord.x - 0.5 * res.x, 0.5 * res.y - frag_coord.y) / res.y;
}

fn watcher(p: vec2f, t: f32) -> f32 {
    // Standing with her back to us: head, hair and scarf on the wind, jacket, skirt, legs.
    let gust = sin(t * 1.7) * 0.5 + sin(t * 2.9 + 1.0) * 0.3;
    var d = length((p - vec2f(0.0, 0.153)) * vec2f(1.06, 1.0)) - 0.0185;
    d = min(d, length(p - vec2f(0.001, 0.159)) - 0.0195);
    // Hair: a widening lock drawn along a waving line.
    for (var i = 0; i < 9; i++) {
        let k = f32(i) / 8.0;
        let at = vec2f(0.008 + 0.062 * k, 0.158 - 0.04 * k + 0.012 * sin(k * 4.0 - t * 3.0) * k + 0.008 * gust * k);
        d = min(d, length(p - at) - 0.0155 * (1.0 - 0.75 * k));
    }
    d = min(d, box(p - vec2f(0.0, 0.132), vec2f(0.006, 0.01)));
    // Jacket and skirt.
    let y = p.y;
    let half = mix(0.017, 0.0215, smoothstep(0.125, 0.085, y)) - 0.006 * smoothstep(0.118, 0.128, y);
    d = min(d, max(abs(p.x) - half, max(y - 0.127, 0.078 - y)));
    let skirt = mix(0.019, 0.036, smoothstep(0.08, 0.047, y));
    let blown = 0.011 * smoothstep(0.08, 0.046, y) * (1.0 + gust);
    d = min(d, max(abs(p.x - blown * 0.6) - skirt, max(y - 0.081, 0.046 - y + 0.003 * sin(p.x * 260.0))));
    d = min(d, min(seg(p, vec2f(-0.0085, 0.05), vec2f(-0.0095, 0.0)), seg(p, vec2f(0.0085, 0.05), vec2f(0.0095, 0.0))) - 0.0046);
    d = min(d, seg(p, vec2f(-0.018, 0.12), vec2f(-0.026, 0.078)) - 0.0052);
    d = min(d, seg(p, vec2f(0.018, 0.12), vec2f(0.026, 0.08)) - 0.0052);
    var last = vec2f(0.004, 0.131);
    for (var i = 1; i < 8; i++) {
        let k = f32(i) / 7.0;
        let next = vec2f(0.004 + 0.092 * k, 0.131 - 0.014 * k + 0.014 * sin(k * 5.0 - t * 3.6) * k);
        d = min(d, seg(p, last, next) - 0.0046 * (1.0 - 0.3 * k));
        last = next;
    }
    return d;
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let p = screen_point(frag_coord);
    let t = piko.time * piko_props.speed;
    let up = clamp(p.y + 0.5, 0.0, 1.0);
    var c = mix(vec3f(1.0, 0.62, 0.42), vec3f(0.79, 0.34, 0.6), smoothstep(0.12, 0.33, up));
    c = mix(c, vec3f(0.3, 0.22, 0.66), smoothstep(0.28, 0.55, up));
    c = mix(c, vec3f(0.04, 0.06, 0.27), smoothstep(0.5, 1.0, up));
    // The milky way, stars at three depths.
    let w = turn(p, 0.72);
    let band = exp(-pow((w.y - 0.12) * 4.6, 2.0));
    let dust = fbm(w * 5.0 + 2.0);
    let dark = smoothstep(0.2, 0.55, up);
    c += (vec3f(0.35, 0.4, 0.95) * dust + vec3f(0.7, 0.3, 0.65) * pow(dust, 3.0) * 1.6) * band * dark * 0.75;
    c += vec3f(0.95, 0.97, 1.0) * (stars(p, 17.0, 0.5, t) * 1.3 + stars(p + 5.0, 34.0, 0.45 - 0.2 * band, t) + stars(p + 9.0, 70.0, 0.5 - 0.35 * band, t) * 0.8) * dark;
    // The comet and its split tail.
    let head = vec2f(-0.2 + 0.02 * sin(t * 0.05), 0.17 + 0.008 * sin(t * 0.07));
    let q = turn(p - head, -0.62);
    let back = max(q.x, 0.0);
    let flow = 0.75 + 0.25 * noise(vec2f(q.x * 9.0 - t * 1.6, q.y * 60.0));
    let blue = exp(-pow(q.y / (0.006 + 0.07 * back), 2.0)) * exp(-back * 2.1) * step(0.0, q.x);
    let curve = q.y + 0.28 * back * back + 0.02 * back;
    let rose = exp(-pow(curve / (0.008 + 0.11 * back), 2.0)) * exp(-back * 2.6) * step(0.0, q.x);
    c += vec3f(0.35, 0.75, 1.0) * blue * flow * 1.15 + vec3f(1.0, 0.45, 0.7) * rose * flow * 0.7;
    c += vec3f(0.85, 0.96, 1.0) * (exp(-length(q) * 95.0) * 1.8 + exp(-length(q) * 20.0) * 0.45);
    // Pieces that break away and burn out.
    for (var i = 0; i < 7; i++) {
        let k = f32(i);
        let age = fract(t * (0.1 + 0.02 * fract(k * 0.7)) + k * 0.377);
        let turn_no = floor(t * (0.1 + 0.02 * fract(k * 0.7)) + k * 0.377);
        let start = vec2f(hash(vec2f(turn_no, k)) * 2.2 - 0.7, 0.28 + 0.3 * hash(vec2f(k, turn_no + 3.0)));
        let dir = normalize(vec2f(-0.82, -0.5));
        let a = start + dir * age * 1.1;
        let s = seg(p, a, a - dir * 0.16 * smoothstep(0.0, 0.15, age));
        let along = clamp(dot(a - p, dir) / 0.16, 0.0, 1.0);
        c += vec3f(0.8, 0.92, 1.0) * exp(-s * 520.0) * (1.0 - along) * smoothstep(0.0, 0.08, age) * smoothstep(0.62, 0.3, age) * dark;
    }
    // A sea of clouds lit from below the horizon.
    for (var i = 0; i < 4; i++) {
        let k = f32(i);
        let x = p.x + t * (0.004 + 0.003 * k) + 2.3 * k;
        // Heaps: round tops of three sizes standing on a slow swell.
        var h = -0.5;
        for (var j = 0; j < 3; j++) {
            let wide = 5.0 * pow(2.1, f32(j));
            for (var m = -1; m <= 1; m++) {
                let cell = floor(x * wide) + f32(m);
                let r = (0.5 + 0.35 * hash(vec2f(cell, k + 7.0 * f32(j)))) / wide;
                let dx = x - (cell + 0.5 + 0.4 * (hash(vec2f(cell, k + 3.0)) - 0.5)) / wide;
                let foot = -0.235 - 0.05 * k + 0.07 * (noise(vec2f(cell / wide * 2.2, k)) - 0.5);
                h = max(h, foot + sqrt(max(r * r - dx * dx, 0.0)) * 0.75 - 0.2 * step(r, abs(dx)));
            }
        }
        let lit = smoothstep(h - 0.05, h, p.y + 0.012 * (noise(p * vec2f(30.0, 60.0) + k) - 0.5));
        let tone = mix(mix(vec3f(0.6, 0.27, 0.56), vec3f(0.17, 0.13, 0.4), k / 3.0), mix(vec3f(1.0, 0.74, 0.62), vec3f(0.62, 0.36, 0.68), k / 3.0), step(0.5, lit) * 0.45 + step(0.86, lit) * 0.55);
        c = mix(c, tone, fill(p.y - h));
    }
    // The hill, its grass, and her.
    let hill = -0.36 - 0.28 * pow(abs(p.x - 0.36), 1.5) + 0.01 * noise(vec2f(p.x * 9.0, 1.0));
    let ink = vec3f(0.035, 0.03, 0.12);
    c = mix(c, ink, blades(p, hill, 0.032, 70.0, t, 5.0));
    let man = watcher(p - vec2f(0.36, -0.356), t);
    c = mix(c, mix(ink, vec3f(0.55, 0.6, 0.95), smoothstep(-0.0035, -0.0005, man) * smoothstep(0.0, -0.02, p.x - 0.36) * 0.6), fill(man));
    return vec4f(c, 1.0);
}
