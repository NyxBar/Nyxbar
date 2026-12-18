// Medieval castle: towers over a misty valley, a great moon, flags and torches.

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

fn ridge(x: f32, seed: f32, rough: f32) -> f32 {
    return (noise(vec2f(x * rough, seed)) - 0.5) + (noise(vec2f(x * rough * 2.7, seed + 9.0)) - 0.5) * 0.4 + (noise(vec2f(x * rough * 7.0, seed + 21.0)) - 0.5) * 0.12;
}

fn stars(p: vec2f, scale: f32, rare: f32, t: f32) -> f32 {
    let g = p * scale;
    let c = floor(g);
    let h = hash(c + 4.7);
    let at = vec2f(hash(c + 1.1), hash(c + 7.3)) * 0.8 + 0.1;
    let d = length(fract(g) - at);
    return step(rare, h) * smoothstep(0.1 * h, 0.0, d) * (0.6 + 0.4 * sin(t * (0.6 + h * 2.0) + h * 80.0));
}

fn screen_point(frag_coord: vec2f) -> vec2f {
    let res = piko.resolution;
    return vec2f(frag_coord.x - 0.5 * res.x, 0.5 * res.y - frag_coord.y) / res.y;
}

fn wall(c0: vec3f, p: vec2f, a: vec2f, b: vec2f, lit: f32, seed: f32) -> vec3f {
    // a: lower left, b: upper right. Merlons on top, coursed stone, light from the moon on the left.
    if p.x < a.x - 0.01 || p.x > b.x + 0.01 || p.y < a.y - 0.01 || p.y > b.y + 0.02 { return c0; }
    let q = (p - a) / (b - a);
    let merlon = step(0.5, fract((p.x - a.x) / 0.0118 + 0.25)) * 0.0078;
    let d = max(max(a.x - p.x, p.x - b.x), max(p.y - b.y - merlon, a.y - p.y));
    if d > 0.01 { return c0; }
    let row = floor(p.y * 150.0);
    let stone = hash(vec2f(floor(p.x * 78.0 + 0.5 * (row % 2.0)), row + seed * 17.0));
    var c = mix(vec3f(0.13, 0.16, 0.28), vec3f(0.31, 0.37, 0.52), smoothstep(0.75, 0.0, q.x) * lit);
    c *= 0.9 + 0.17 * stone;
    c = mix(c, vec3f(0.62, 0.72, 0.9), smoothstep(0.003, 0.0, p.x - a.x) * 0.5 * lit);
    c *= mix(0.62, 1.0, smoothstep(0.0, 0.5, q.y));
    c = mix(c, c * 0.6, step(abs(p.y - b.y + 0.004), 0.0014));
    return mix(c0, c, fill(d));
}

fn window_light(c0: vec3f, p: vec2f, at: vec2f, size: vec2f, t: f32, k: f32) -> vec3f {
    let q = p - at;
    if dot(q, q) > 0.0055 { return c0; }
    let d = min(box(q, size), length(q - vec2f(0.0, size.y)) - size.x);
    let flick = 0.82 + 0.18 * noise(vec2f(t * (2.3 + fract(k * 0.7)), k * 9.0));
    var c = mix(c0, vec3f(1.0, 0.69, 0.27) * flick * 1.1, fill(d));
    c = mix(c, vec3f(0.2, 0.11, 0.1), fill(max(abs(q.x) - 0.0007, d)));
    return c + vec3f(1.0, 0.5, 0.15) * exp(-max(length(q), 0.0) * 62.0) * 0.36 * flick;
}

fn spire(c0: vec3f, p: vec2f, x: f32, y: f32, half: f32, tall: f32) -> vec3f {
    let q = p - vec2f(x, y);
    if abs(q.x) > half * 1.3 || q.y < -0.004 || q.y > tall + 0.004 { return c0; }
    // Slightly hollow sides, eaves past the wall.
    let h = clamp(q.y / tall, 0.0, 1.0);
    let w = half * (1.22 * (1.0 - h) - 0.2 * h * (1.0 - h));
    let d = max(abs(q.x) - w, max(q.y - tall, -q.y));
    var c = mix(vec3f(0.3, 0.17, 0.33), vec3f(0.13, 0.075, 0.2), smoothstep(-half * 0.7, half * 0.5, q.x));
    c *= 0.86 + 0.14 * step(0.25, fract(q.y * 125.0));
    c = mix(c, vec3f(0.6, 0.56, 0.8), smoothstep(0.0028, 0.0, q.x + w) * 0.7);
    return mix(c0, c, fill(d));
}

fn flag(c0: vec3f, p: vec2f, at: vec2f, size: f32, t: f32, k: f32, tint: vec3f) -> vec3f {
    let q = (p - at) / size;
    if q.x < -0.1 || q.x > 1.1 || q.y < -0.1 || q.y > 1.2 { return c0; }
    var c = mix(c0, vec3f(0.16, 0.14, 0.24), fill(box(q - vec2f(0.0, 0.5), vec2f(0.02, 0.5)) * size));
    let x = q.x;
    let wave = 0.085 * sin(x * 6.5 - t * 4.2 + k) * x * 1.2;
    let notch = 0.22 * (1.0 - abs(q.y - 0.75 - wave) / 0.2);
    let d = max(max(-x, x - 1.02 + max(notch, 0.0)), abs(q.y - 0.75 - wave) - 0.2);
    let shade = 0.8 + 0.3 * cos(x * 6.5 - t * 4.2 + k);
    let emblem = fill((min(abs(q.y - 0.75 - wave), abs(x - 0.36)) - 0.04) * size) * step(max(abs(q.y - 0.75 - wave) - 0.15, abs(x - 0.36) - 0.2), 0.0);
    c = mix(c, mix(tint, vec3f(0.98, 0.86, 0.5), emblem) * shade, fill(d * size));
    return c;
}

fn fir_row(p: vec2f, h: f32, size: f32, seed: f32, t: f32) -> f32 {
    if p.y < h - 0.003 { return 1.0; }
    if p.y > h + size * 3.3 { return 0.0; }
    var a = fill(p.y - h);
    for (var j = -1; j <= 1; j++) {
        let x = p.x / size + seed * 3.0;
        let cell = floor(x) + f32(j);
        let r = hash(vec2f(cell, seed));
        let tall = size * (1.5 + 1.7 * r);
        let q = vec2f((x - cell - 0.5 - 0.4 * (r - 0.5)) * size, p.y - h + 0.1 * size);
        let v = clamp(q.y / tall, 0.0, 1.0);
        let lean = 0.03 * size * sin(t * 0.8 + cell) * v * v;
        let tier = fract(v * 6.0);
        let w = size * 0.48 * (1.0 - v) * (0.62 + 0.46 * (1.0 - tier));
        a = max(a, fill(max(abs(q.x - lean) - w, max(q.y - tall, -q.y))));
    }
    return a;
}

fn bats(p: vec2f, t: f32) -> f32 {
    var a = 0.0;
    for (var i = 0; i < 9; i++) {
        let k = f32(i);
        let s = t * (0.16 + 0.03 * fract(k * 0.37)) + k * 2.4;
        let c = vec2f(0.15 + 0.33 * sin(s) + 0.05 * sin(s * 3.1 + k), 0.24 + 0.085 * sin(s * 1.7 + k) + 0.016 * k * 0.5);
        let q = (p - c) / (0.012 + 0.005 * fract(k * 0.61));
        let f = 0.7 * sin(t * 11.0 + k * 2.0);
        let x = abs(q.x);
        let top = x * f + 0.3 * (1.0 - x) * step(x, 1.0);
        let under = x * f - 0.16 * abs(sin(x * 6.3));
        a = max(a, fill(max(max(q.y - top, under - q.y), x - 1.0) * 0.012));
    }
    return a;
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let p = screen_point(frag_coord);
    let t = piko.time * piko_props.speed;
    var c = mix(vec3f(0.28, 0.36, 0.6), vec3f(0.035, 0.045, 0.15), smoothstep(-0.22, 0.48, p.y));
    c += vec3f(0.85, 0.92, 1.0) * (stars(p, 20.0, 0.55, t) + 0.7 * stars(p + 3.0, 41.0, 0.62, t)) * smoothstep(0.0, 0.3, p.y);
    let o = vec2f(-0.33, 0.17);
    let m = length(p - o);
    c += vec3f(0.45, 0.55, 0.85) * (exp(-m * 3.6) * 0.65 + exp(-max(m - 0.17, 0.0) * 22.0) * 0.4);
    let q = (p - o) / 0.17;
    let maria = smoothstep(0.42, 0.62, fbm(q * 1.7 + 4.0)) * 0.6 + 0.25 * smoothstep(0.5, 0.7, fbm(q * 4.2 + 9.0));
    c = mix(c, mix(vec3f(1.0, 0.98, 0.88), vec3f(0.72, 0.76, 0.84), maria) * (1.0 - 0.16 * length(q) * length(q)), fill(m - 0.17));
    for (var i = 0; i < 5; i++) {
        let k = f32(i);
        let y = -0.02 + 0.092 * k;
        if abs(p.y - y) > 0.16 { continue; }
        let n = fbm(vec2f(p.x * 1.4 + k * 7.0 + t * 0.016 * (1.0 + 0.5 * k), (p.y - y) * 9.0)) - 0.42 - abs(p.y - y) * 3.6;
        let edge = exp(-m * 4.0);
        c = mix(c, mix(vec3f(0.12, 0.15, 0.31), vec3f(0.65, 0.74, 0.95), edge * smoothstep(0.35, 0.0, n * 6.0)), clamp(n * 9.0, 0.0, 0.86));
    }
    c = mix(c, vec3f(0.03, 0.03, 0.08), bats(p, t));
    for (var i = 0; i < 2; i++) {
        let k = f32(i);
        let h = -0.1 - 0.05 * k + 0.14 * ridge(p.x + 3.0 * k, 5.0 + k, 1.9);
        c = mix(c, mix(vec3f(0.22, 0.29, 0.5), vec3f(0.14, 0.19, 0.37), k) + vec3f(0.16, 0.2, 0.3) * smoothstep(h - 0.03, h - 0.2, p.y), fill(p.y - h));
    }
    // The rock it stands on.
    let x = p.x - 0.28;
    let rock = -0.1 - 0.9 * pow(max(abs(x + 0.01) - 0.31, 0.0), 0.8) + 0.02 * noise(vec2f(p.x * 24.0, 2.0)) - 0.014 * noise(vec2f(p.x * 60.0, 4.0));
    let face = noise(vec2f(p.x * 30.0 + p.y * 12.0, p.y * 26.0)) * 0.6 + noise(vec2f(p.x * 75.0 - p.y * 20.0, p.y * 55.0)) * 0.4;
    // Towers at the back first.
    let s = p - vec2f(0.28, -0.1);
    c = wall(c, s, vec2f(-0.05, 0.0), vec2f(0.036, 0.285), 1.0, 1.0);
    c = spire(c, s, -0.007, 0.293, 0.043, 0.135);
    c = flag(c, s, vec2f(-0.007, 0.425), 0.066, t, 0.0, vec3f(0.78, 0.17, 0.2));
    c = wall(c, s, vec2f(-0.168, 0.0), vec2f(-0.11, 0.2), 1.0, 2.0);
    c = spire(c, s, -0.139, 0.208, 0.029, 0.105);
    c = flag(c, s, vec2f(-0.139, 0.31), 0.05, t, 1.3, vec3f(0.2, 0.38, 0.75));
    c = wall(c, s, vec2f(0.1, 0.0), vec2f(0.162, 0.225), 0.8, 3.0);
    c = spire(c, s, 0.131, 0.233, 0.031, 0.115);
    c = flag(c, s, vec2f(0.131, 0.346), 0.05, t, 2.6, vec3f(0.78, 0.17, 0.2));
    c = wall(c, s, vec2f(-0.115, 0.0), vec2f(0.115, 0.135), 0.9, 4.0);
    // A gabled hall.
    let hall = max(abs(s.x + 0.052) * 0.9 + s.y - 0.215, 0.135 - s.y);
    c = mix(c, vec3f(0.19, 0.11, 0.24) * (0.86 + 0.14 * step(0.3, fract(s.y * 120.0))), fill(hall) * step(abs(s.x + 0.052), 0.062));
    c = wall(c, s, vec2f(-0.275, -0.02), vec2f(0.285, 0.068), 0.85, 5.0);
    c = wall(c, s, vec2f(-0.312, -0.06), vec2f(-0.245, 0.125), 1.0, 6.0);
    c = spire(c, s, -0.2785, 0.133, 0.0335, 0.088);
    c = wall(c, s, vec2f(0.245, -0.06), vec2f(0.315, 0.118), 0.8, 7.0);
    c = spire(c, s, 0.28, 0.126, 0.035, 0.09);
    c = wall(c, s, vec2f(-0.066, -0.03), vec2f(0.066, 0.1), 1.0, 8.0);
    // The gate with its portcullis.
    let g = s - vec2f(0.0, 0.0);
    let door = min(box(g - vec2f(0.0, 0.012), vec2f(0.025, 0.032)), length(g - vec2f(0.0, 0.044)) - 0.025);
    c = mix(c, vec3f(0.95, 0.52, 0.17) * (0.55 + 0.1 * noise(vec2f(t * 2.0, 3.0))), fill(door));
    c = mix(c, vec3f(0.07, 0.05, 0.1), fill(max(door, min(abs(fract(g.x / 0.0098) - 0.5) * 0.0098, abs(fract(g.y / 0.0115) - 0.5) * 0.0115) - 0.0011)));
    var W = array<vec3f, 15>(vec3f(-0.02, 0.235, 1.0), vec3f(0.006, 0.235, 2.0), vec3f(-0.007, 0.18, 3.0), vec3f(-0.139, 0.165, 4.0), vec3f(0.131, 0.185, 5.0), vec3f(0.131, 0.14, 6.0), vec3f(-0.085, 0.1, 7.0), vec3f(-0.05, 0.16, 8.0), vec3f(0.086, 0.1, 9.0), vec3f(-0.279, 0.09, 10.0), vec3f(0.28, 0.083, 11.0), vec3f(-0.2, 0.028, 12.0), vec3f(-0.13, 0.028, 13.0), vec3f(0.14, 0.028, 14.0), vec3f(0.2, 0.028, 15.0));
    for (var i = 0; i < 15; i++) {
        c = window_light(c, s, W[i].xy, vec2f(0.0036, 0.0075), t, W[i].z);
    }
    let ground = mix(vec3f(0.09, 0.11, 0.21), vec3f(0.25, 0.3, 0.45), smoothstep(0.45, 0.8, face) * smoothstep(0.25, -0.3, x));
    c = mix(c, ground, fill(p.y - rock));
    // Torches by the gate and down the road.
    for (var i = 0; i < 6; i++) {
        let k = f32(i);
        let at = select(vec2f(0.28 + 0.044 * (k * 2.0 - 1.0), -0.072), vec2f(0.28 - 0.1 * (k - 1.0) + 0.02 * sin(k * 3.0), -0.135 - 0.052 * (k - 1.0)), i > 1);
        let f = p - at;
        let lick = 0.0035 * sin(t * 9.0 + k * 3.0 + f.y * 240.0);
        let flame = length(vec2f(f.x + lick * clamp(f.y / 0.02, 0.0, 1.5), (f.y - 0.004) * 0.52)) - 0.0056 * (1.0 - clamp(f.y / 0.026, 0.0, 1.0));
        c = mix(c, vec3f(0.1, 0.06, 0.07), fill(box(f - vec2f(0.0, -0.012), vec2f(0.0012, 0.013))));
        c = mix(c, mix(vec3f(1.0, 0.45, 0.1), vec3f(1.0, 0.92, 0.55), fill(flame + 0.0025)), fill(flame) * step(-0.004, f.y));
        c += vec3f(1.0, 0.48, 0.14) * (exp(-length(f) * 26.0) * 0.5 + exp(-length(f) * 85.0) * 0.4) * (0.82 + 0.18 * noise(vec2f(t * 6.0, k)));
    }
    // Firs and mist by turns, nearer and nearer.
    for (var i = 0; i < 4; i++) {
        let k = f32(i);
        let h = -0.3 - 0.052 * k + 0.07 * ridge(p.x + 2.0 * k, 9.0 + k, 1.7) - 0.06 * exp(-pow((p.x - 0.1) * 3.0, 2.0)) * (1.0 - 0.2 * k);
        let mist = fbm(vec2f(p.x * 1.9 - t * (0.028 + 0.012 * k) + 4.0 * k, p.y * 7.0 + 0.15 * sin(t * 0.2 + k)));
        c = mix(c, vec3f(0.5, 0.6, 0.83), clamp(mist * 1.25 - 0.2, 0.0, 1.0) * exp(-pow((p.y - h - 0.035) * 13.0, 2.0)) * (0.72 - 0.1 * k));
        c = mix(c, mix(vec3f(0.13, 0.18, 0.33), vec3f(0.02, 0.03, 0.08), k / 3.0), fir_row(p, h, 0.024 + 0.015 * k, 2.0 + k, t));
    }
    return vec4f(c, 1.0);
}
