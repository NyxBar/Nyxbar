// Summer sky: a towering cloud in three flat tones over a windy meadow, wires along the road. Anime style.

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

fn turn(p: vec2f, a: f32) -> vec2f {
    return vec2f(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a));
}

fn ridge(x: f32, seed: f32, rough: f32) -> f32 {
    return (noise(vec2f(x * rough, seed)) - 0.5) + (noise(vec2f(x * rough * 2.7, seed + 9.0)) - 0.5) * 0.4 + (noise(vec2f(x * rough * 7.0, seed + 21.0)) - 0.5) * 0.12;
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

fn birds(p: vec2f, t: f32) -> f32 {
    var a = 0.0;
    if abs(p.y) > 0.075 { return a; }
    for (var i = 0; i < 6; i++) {
        let k = f32(i);
        let c = vec2f(fract(0.17 * k + t * 0.008 * (1.0 + 0.2 * k)) * 2.6 - 1.3, 0.0) + vec2f(0.05 * k, 0.035 * sin(k * 2.4) + 0.01 * sin(t * 0.7 + k));
        let q = (p - c) / (0.011 + 0.004 * fract(k * 0.37));
        let flap = 0.45 + 0.4 * sin(t * 5.0 + k * 1.7);
        let wing = abs(q.y - (abs(q.x) * flap - abs(q.x) * abs(q.x) * 0.35));
        a = max(a, fill((wing - 0.14) * 0.01) * step(abs(q.x), 1.2));
    }
    return a;
}

fn screen_point(frag_coord: vec2f) -> vec2f {
    let res = piko.resolution;
    return vec2f(frag_coord.x - 0.5 * res.x, 0.5 * res.y - frag_coord.y) / res.y;
}

// Signed distance to a heap of round puffs, its edge broken up by noise.
fn heap(p: vec2f, seed: f32, t: f32) -> f32 {
    var d = 9.0;
    for (var i = 0; i < 22; i++) {
        let k = f32(i);
        // Wide at the foot, heaped up towards a leaning top.
        let up = pow(k / 21.0, 1.1);
        let wide = mix(0.46, 0.1, sqrt(up));
        let side = (hash(vec2f(k * 3.1, seed)) * 0.5 + fract(k * 0.5) * 0.5) * 2.0 - 0.75;
        let c = vec2f(side * wide + 0.07 * up, up * 0.5) + 0.006 * vec2f(sin(t * 0.21 + k), cos(t * 0.17 + k * 2.0));
        let size = mix(0.125, 0.07, up) * (0.75 + 0.5 * fract(k * 0.381));
        d = min(d, length(p - c) - size);
    }
    let puff = (noise(p * 16.0 + seed) - 0.5) * 0.034 + (noise(p * 38.0 + seed) - 0.5) * 0.013;
    return max(d + puff, -p.y - 0.05 + puff * 0.6);
}

fn cloud(c: vec3f, p: vec2f, seed: f32, t: f32, far: f32) -> vec3f {
    if abs(p.x) > 0.66 || p.y < -0.1 || p.y > 0.66 { return c; }
    let d = heap(p, seed, t);
    if d > 0.02 {
        return c;
    }
    // Light from the upper left: how deep the cloud is in that direction decides the tone.
    let l1 = heap(p + vec2f(-0.03, 0.045), seed, t);
    let l2 = heap(p + vec2f(-0.055, 0.09), seed, t);
    var tone = vec3f(0.6, 0.72, 0.93);
    tone = mix(tone, vec3f(0.79, 0.87, 0.98), smoothstep(-0.052, -0.044, l2));
    tone = mix(tone, vec3f(0.94, 0.97, 1.0), smoothstep(-0.028, -0.021, l1));
    tone = mix(tone, vec3f(1.0), smoothstep(-0.008, -0.003, l1));
    tone = mix(tone, vec3f(0.62, 0.8, 0.96), smoothstep(0.12, -0.06, p.y) * 0.6);
    return mix(c, mix(tone, vec3f(0.6, 0.8, 0.97), far), fill(d));
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let p = screen_point(frag_coord);
    let t = piko.time * piko_props.speed;
    var c = mix(vec3f(0.62, 0.86, 0.98), vec3f(0.1, 0.4, 0.86), smoothstep(-0.25, 0.5, p.y));
    c = mix(c, vec3f(0.04, 0.24, 0.68), smoothstep(0.25, 0.75, p.y + p.x * 0.18) * 0.7);
    let wide = piko.resolution.x / piko.resolution.y * 0.5 + 0.8;
    // Thin high clouds and a plane's trail.
    let high = fbm(vec2f(p.x * 1.3 + p.y * 2.0 - t * 0.008, p.y * 9.0)) - 0.5;
    c = mix(c, vec3f(0.9, 0.96, 1.0), clamp(high * 5.0, 0.0, 0.5) * smoothstep(0.1, 0.35, p.y));
    let head = fract(t * 0.006) * 3.0 - 1.2;
    let q = turn(p - vec2f(0.0, 0.33), -0.17);
    c = mix(c, vec3f(1.0), fill(abs(q.y) - 0.0016 - 0.0035 * clamp(head - q.x, 0.0, 1.0)) * step(q.x, head) * exp(-max(head - q.x, 0.0) * 2.2));
    // Far heaps, then the tower.
    c = cloud(c, (p - vec2f(-0.62 + 0.02 * sin(t * 0.03), -0.2)) * 1.9, 4.0, t, 0.35);
    let drift = fract(t * 0.0035 + 0.55) * 2.0 * wide - wide;
    c = cloud(c, (p - vec2f(drift, -0.21)) * 2.3, 9.0, t, 0.28);
    c = cloud(c, (p - vec2f(0.3 + 0.03 * sin(t * 0.02), -0.22)) * 0.98, 1.0, t, 0.0);
    // Distant hills.
    let h0 = -0.2 + 0.07 * ridge(p.x, 2.0, 2.0);
    c = mix(c, mix(vec3f(0.3, 0.56, 0.72), vec3f(0.55, 0.79, 0.88), smoothstep(h0, h0 - 0.08, p.y)), fill(p.y - h0));
    let h1 = -0.245 + 0.05 * ridge(p.x + 5.0, 5.0, 3.0) + 0.008 * noise(vec2f(p.x * 60.0, 3.0));
    c = mix(c, vec3f(0.15, 0.42, 0.38), fill(p.y - h1));
    // Poles and sagging wires, smaller into the distance.
    for (var i = 0; i < 4; i++) {
        let k = f32(i);
        let s = pow(0.6, k);
        let x = -0.74 + 0.56 * (1.0 - pow(0.6, k)) / 0.4 * 0.62;
        let foot = -0.33 + 0.028 * k;
        let top = foot + 0.6 * s;
        let dark = mix(vec3f(0.12, 0.16, 0.26), vec3f(0.34, 0.5, 0.66), k * 0.22);
        var d = box(p - vec2f(x, (foot + top) * 0.5), vec2f(0.0085 * s, 0.3 * s));
        d = min(d, box(p - vec2f(x, top - 0.05 * s), vec2f(0.075 * s, 0.0055 * s)));
        d = min(d, box(p - vec2f(x, top - 0.11 * s), vec2f(0.055 * s, 0.005 * s)));
        d = min(d, box(p - vec2f(x + 0.026 * s, top - 0.17 * s), vec2f(0.015 * s, 0.028 * s)));
        c = mix(c, dark, fill(d));
        let s2 = s * 0.6;
        let x2 = -0.74 + 0.56 * (1.0 - pow(0.6, k + 1.0)) / 0.4 * 0.62;
        let top2 = -0.33 + 0.028 * (k + 1.0) + 0.6 * s2;
        for (var w = 0; w < 4; w++) {
            let off = (f32(w) - 1.5) * 0.045;
            let a = vec2f(x + off * s, top - 0.044 * s);
            let b = vec2f(x2 + off * s2, top2 - 0.044 * s2);
            let u = clamp((p.x - a.x) / (b.x - a.x), 0.0, 1.0);
            let y = mix(a.y, b.y, u) - 0.075 * s * 4.0 * u * (1.0 - u) * (1.0 + 0.08 * sin(t * 1.2 + k));
            c = mix(c, dark, fill(abs(p.y - y) - 0.0011 * (0.5 + s)) * step(a.x, p.x) * step(p.x, b.x));
        }
    }
    c = mix(c, vec3f(0.1, 0.15, 0.3), birds(p - vec2f(0.0, 0.13), t));
    // The meadow: gusts run over it as light bands, blades in front.
    let g1 = -0.3 + 0.03 * ridge(p.x + 2.0, 8.0, 1.7);
    let gust = smoothstep(0.5, 0.56, noise(vec2f(p.x * 3.0 - t * 0.7, (p.y - t * 0.05) * 15.0)));
    c = mix(c, mix(vec3f(0.27, 0.62, 0.28), vec3f(0.55, 0.83, 0.36), gust), blades(p, g1, 0.018, 150.0, t, 1.0));
    c = mix(c, mix(vec3f(0.16, 0.5, 0.25), vec3f(0.36, 0.72, 0.3), gust), blades(p, g1 - 0.075, 0.05, 80.0, t, 2.0));
    let front = blades(p, -0.475 + 0.02 * ridge(p.x, 4.0, 2.0), 0.15, 34.0, t, 3.0);
    c = mix(c, mix(vec3f(0.05, 0.27, 0.2), vec3f(0.13, 0.47, 0.24), smoothstep(-0.5, -0.34, p.y)), front);
    // Fluff lit by the sun.
    for (var i = 0; i < 2; i++) {
        let g = (p + vec2f(-t * 0.05, -t * 0.013 + 0.02 * sin(t * 0.5 + p.x * 4.0))) * (7.0 + 5.0 * f32(i));
        let cell = floor(g);
        let h = hash(cell + f32(i) * 5.0);
        if h > 0.72 {
            c = mix(c, vec3f(1.0), smoothstep(0.05, 0.015, length(fract(g) - 0.5 - 0.25 * vec2f(sin(h * 60.0), cos(h * 33.0)))) * 0.85);
        }
    }
    return vec4f(c, 1.0);
}
