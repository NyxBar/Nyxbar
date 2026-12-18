// Viking ship: a longship under sail on a dark sea, mountains, the northern lights.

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

fn screen_point(frag_coord: vec2f) -> vec2f {
    let res = piko.resolution;
    return vec2f(frag_coord.x - 0.5 * res.x, 0.5 * res.y - frag_coord.y) / res.y;
}

fn swell(x: f32, t: f32, k: f32) -> f32 {
    return (0.011 + 0.0035 * k) * sin(x * (9.0 - 1.1 * k) + t * (0.7 + 0.12 * k) + k * 2.0) + 0.006 * sin(x * (21.0 - 2.0 * k) - t * 1.1 + k) + 0.0025 * sin(x * 52.0 + t * 1.9 + k * 3.0);
}

fn curtains(p: vec2f, t: f32) -> vec3f {
    var c = vec3f(0.0);
    for (var i = 0; i < 3; i++) {
        let k = f32(i);
        let x = p.x * (0.9 + 0.2 * k) + k * 1.7;
        let fold = 0.085 * sin(x * 2.3 + t * 0.16 + k) + 0.05 * sin(x * 5.1 - t * 0.23) + 0.06 * (noise(vec2f(x * 1.7 + t * 0.07, k)) - 0.5);
        let foot = 0.03 + 0.095 * k + fold;
        let h = p.y - foot;
        let rays = 0.45 + 0.55 * noise(vec2f(x * 26.0 + 3.0 * fold * 20.0 + t * 0.35, k * 3.0 + t * 0.12));
        let body = smoothstep(-0.012, 0.018, h) * exp(-max(h, 0.0) * (5.4 - k)) * rays;
        let tint = mix(vec3f(0.14, 1.0, 0.55), vec3f(0.42, 0.28, 1.0), smoothstep(0.02, 0.3, h));
        c += (tint + vec3f(0.9, 0.2, 0.6) * smoothstep(0.02, -0.01, h) * 0.5) * body * (0.8 - 0.17 * k);
    }
    return c;
}

fn sky(p: vec2f, t: f32) -> vec3f {
    var c = mix(vec3f(0.1, 0.23, 0.34), vec3f(0.015, 0.03, 0.1), smoothstep(-0.16, 0.36, p.y));
    c += vec3f(0.9, 0.96, 1.0) * (stars(p, 19.0, 0.5, t) + stars(p + 4.0, 38.0, 0.6, t) * 0.8) * smoothstep(-0.05, 0.2, p.y);
    c += curtains(p, t) * 0.95;
    let m = length(p - vec2f(0.6, 0.31));
    c += vec3f(0.55, 0.7, 0.9) * exp(-m * 12.0) * 0.5;
    c = mix(c, vec3f(0.95, 0.98, 1.0), fill(m - 0.034) * smoothstep(-0.002, 0.003, length(p - vec2f(0.585, 0.317)) - 0.032));
    for (var i = 0; i < 2; i++) {
        let k = f32(i);
        let x = p.x + 4.0 * k;
        let rise = (0.17 - 0.06 * k) * pow(abs(noise(vec2f(x * 2.1, 3.0 + k)) * 2.0 - 1.0), 0.8) + 0.06 * noise(vec2f(x * 7.0, k)) + 0.012 * noise(vec2f(x * 40.0, k));
        let h = -0.15 + rise - 0.015 * k;
        let snow = smoothstep(0.0, 0.012, noise(vec2f(x * 22.0 + p.y * 24.0, p.y * 34.0)) * 0.07 - (h - p.y) + 0.018 - 0.01 * k);
        let rock = mix(vec3f(0.055, 0.12, 0.19), vec3f(0.03, 0.065, 0.12), k);
        c = mix(c, mix(rock, vec3f(0.36, 0.6, 0.64) * (1.0 - 0.35 * k), snow * 0.8) + vec3f(0.02, 0.07, 0.07) * smoothstep(h - 0.09, h - 0.16, p.y), fill(p.y - h));
    }
    return c;
}

fn ship(c0: vec3f, p: vec2f, t: f32) -> vec3f {
    var c = c0;
    if abs(p.x) > 0.42 || p.y < -0.07 || p.y > 0.4 { return c; }
    let wood = vec3f(0.2, 0.1, 0.07);
    let ink = vec3f(0.045, 0.028, 0.04);
    // Mast, yard, stays.
    c = mix(c, ink, fill(box(p - vec2f(0.0, 0.17), vec2f(0.0034, 0.17))));
    c = mix(c, ink, fill(min(seg(p, vec2f(0.0, 0.335), vec2f(0.215, 0.06)), seg(p, vec2f(0.0, 0.335), vec2f(-0.215, 0.065))) - 0.0007));
    // The square sail fills with the wind; its stripes follow.
    let v = clamp((p.y - 0.1) / 0.205, 0.0, 1.0);
    let puff = sin(v * 3.1416) * (0.03 + 0.005 * sin(t * 1.1)) + 0.004 * sin(v * 9.0 - t * 2.4);
    let x = p.x - puff;
    let half = 0.118 + 0.012 * (1.0 - v);
    let foot = 0.1 + 0.014 * cos(x / half * 1.57) + 0.003 * sin(t * 1.7 + x * 20.0);
    let d = max(abs(x) - half, max(p.y - 0.305, foot - p.y));
    let u = x / half;
    var cloth = mix(vec3f(0.93, 0.87, 0.74), vec3f(0.69, 0.13, 0.13), step(0.5, fract(u * 3.0 + 0.25)));
    cloth *= 0.62 + 0.34 * smoothstep(-1.0, 0.5, u) - 0.16 * smoothstep(0.6, 1.0, u) + 0.07 * sin(u * 19.0 + v * 4.0 + sin(t) * 0.3);
    // A raven's eye of knots in the middle: two rings and a cross, our own device.
    let e = length(vec2f(x, p.y - 0.212));
    cloth = mix(cloth, vec3f(0.07, 0.05, 0.07), max(fill(abs(e - 0.036) - 0.0032), max(fill(abs(e - 0.0175) - 0.0026), fill(min(abs(x), abs(p.y - 0.212)) - 0.0018) * step(e, 0.036) * step(0.0175, e))));
    cloth += vec3f(0.03, 0.16, 0.1) * v;
    c = mix(c, cloth, fill(d));
    c = mix(c, ink, fill(seg(p, vec2f(-0.125, 0.307), vec2f(0.125, 0.307)) - 0.0034));
    let flag = p - vec2f(0.0, 0.343);
    c = mix(c, vec3f(0.72, 0.15, 0.13), fill(max(abs(flag.y - 0.005 * sin(flag.x * 70.0 - t * 5.0)) - 0.009 * (1.0 - flag.x / 0.06), max(-flag.x, flag.x - 0.06))));
    // Hull: overlapping planks, stems curling up at both ends.
    let n = abs(p.x) / 0.235;
    let rail = 0.03 + 0.052 * pow(min(n, 1.2), 3.4);
    let keel = -0.026 + 0.056 * pow(min(n, 1.2), 2.6);
    let hull = max(max(p.y - rail, keel - p.y), abs(p.x) - 0.235);
    let plank = (p.y - keel) / max(rail - keel, 0.001) * 4.0;
    c = mix(c, mix(wood, vec3f(0.42, 0.23, 0.13), fract(plank) * 0.75) * (0.8 + 0.4 * smoothstep(-0.2, 0.2, p.x)), fill(hull));
    for (var i = 0; i < 2; i++) {
        let side = f32(i) * 2.0 - 1.0;
        let q = vec2f(p.x * side, p.y);
        var stem = seg(q, vec2f(0.222, 0.055), vec2f(0.25, 0.1)) - 0.0075;
        stem = min(stem, seg(q, vec2f(0.25, 0.1), vec2f(0.253, 0.138)) - 0.0062);
        if i == 1 {
            // The dragon: jaw, brow, crest.
            stem = min(stem, seg(q, vec2f(0.253, 0.138), vec2f(0.268, 0.155)) - 0.0075);
            stem = min(stem, seg(q, vec2f(0.268, 0.157), vec2f(0.294, 0.152)) - 0.0046);
            stem = min(stem, seg(q, vec2f(0.268, 0.147), vec2f(0.287, 0.1405)) - 0.0026);
            stem = min(stem, min(seg(q, vec2f(0.262, 0.162), vec2f(0.247, 0.176)), seg(q, vec2f(0.256, 0.152), vec2f(0.24, 0.161))) - 0.0024);
            c = mix(c, vec3f(0.24, 0.12, 0.08), fill(stem));
            c = mix(c, vec3f(1.0, 0.76, 0.25), fill(length(q - vec2f(0.272, 0.158)) - 0.0018));
        } else {
            let curl = q - vec2f(0.238, 0.145);
            stem = min(stem, abs(length(curl) - 0.0155) - 0.0035 + 0.02 * step(0.0, 0.0) * 0.0);
            c = mix(c, vec3f(0.24, 0.12, 0.08), fill(stem));
        }
    }
    // Shields along the rail, heads above them, oars.
    for (var i = 0; i < 9; i++) {
        let k = f32(i) - 4.0;
        let x0 = k * 0.0395;
        if p.y > 0.1 || abs(p.x - x0) > 0.06 { continue; }
        let y0 = 0.03 + 0.052 * pow(abs(x0) / 0.235, 3.4);
        let man = p - vec2f(x0 + 0.013, y0 + 0.018 + 0.0015 * sin(t * 2.0 + k));
        c = mix(c, vec3f(0.1, 0.07, 0.09), fill(min(length(man) - 0.0075, box(man - vec2f(0.0, -0.014), vec2f(0.0085, 0.01)))));
        c = mix(c, vec3f(0.5, 0.55, 0.6), fill(max(length(man) - 0.0082, 0.001 - man.y)));
        let row = t * 1.5;
        c = mix(c, vec3f(0.26, 0.15, 0.1), fill(seg(p, vec2f(x0, y0 - 0.01), vec2f(x0 - 0.032 + 0.017 * sin(row), -0.047 + 0.009 * cos(row))) - 0.0015));
        let s = p - vec2f(x0, y0 - 0.004);
        let r = length(s);
        let a = atan2(s.y, s.x);
        let paint = select(vec3f(0.77, 0.6, 0.2), select(vec3f(0.16, 0.34, 0.45), vec3f(0.7, 0.16, 0.13), i % 3 == 0), i % 3 != 1);
        c = mix(c, mix(paint, vec3f(0.9, 0.85, 0.72), step(0.5, fract(a / 1.5708 + 0.1 * k))) * (0.7 + 12.0 * max(s.y + 0.006, 0.0)), fill(r - 0.0178));
        c = mix(c, vec3f(0.11, 0.08, 0.08), fill(abs(r - 0.0178) - 0.0012));
        c = mix(c, vec3f(0.72, 0.75, 0.78), fill(r - 0.0042));
    }
    // A lantern at the stern.
    let lamp = length(p - vec2f(-0.19, 0.1));
    c += vec3f(1.0, 0.6, 0.22) * (exp(-lamp * 85.0) * 1.3 + exp(-lamp * 17.0) * 0.4) * (0.86 + 0.14 * noise(vec2f(t * 5.0, 1.0)));
    return c;
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let p = screen_point(frag_coord);
    let t = piko.time * piko_props.speed;
    var c = sky(p, t);
    for (var i = 0; i < 6; i++) {
        let k = f32(i);
        let base = -0.155 - 0.033 * k - 0.0065 * k * k;
        if i == 3 {
            let x0 = -0.06 + 0.05 * sin(t * 0.05);
            let ride = base + 0.004 + swell(x0, t, 3.0) * 1.2;
            let pitch = (swell(x0 + 0.17, t, 3.0) - swell(x0 - 0.17, t, 3.0)) * 1.6;
            let q = turn(p - vec2f(x0, ride), -pitch);
            c = ship(c, q / 1.16, t);
        }
        let h = base + swell(p.x, t, k);
        let deep = h - p.y;
        if deep < -0.002 { continue; }
        // The next wave hides this one.
        if i < 5 && i != 2 && p.y < base - 0.033 - 0.0065 * (2.0 * k + 1.0) + swell(p.x, t, k + 1.0) - 0.002 { continue; }
        // Each wave mirrors the lights above it.
        let mirror = curtains(vec2f(p.x + 0.04 * sin(p.y * 70.0 + t), 0.07 + deep * 2.1), t);
        let foam = smoothstep(0.0055, 0.0, deep) * (0.35 + 0.65 * noise(vec2f(p.x * 46.0 - t * 1.5, k)));
        let band = step(0.6, noise(vec2f(p.x * 10.0 - t * 0.3, p.y * 130.0 + t * 0.6)));
        var sea = mix(vec3f(0.035, 0.12, 0.19), vec3f(0.012, 0.035, 0.075), k / 5.0) + mirror * (0.2 + 0.23 * band) * (1.0 - 0.1 * k);
        sea = mix(sea, vec3f(0.62, 0.92, 0.9), foam * 0.55);
        c = mix(c, sea, fill(-deep));
    }
    // Spray and snow on the wind.
    for (var i = 0; i < 3; i++) {
        let k = f32(i);
        let g = (p + vec2f(t * 0.05 * (1.0 + 0.5 * k), t * 0.045)) * (10.0 + 7.0 * k);
        let cell = floor(g);
        let h = hash(cell + k * 5.0);
        if h > 0.66 {
            c += vec3f(0.7, 0.9, 1.0) * smoothstep(0.065, 0.0, length(fract(g) - 0.5 - 0.3 * vec2f(sin(h * 50.0 + t), cos(h * 33.0)))) * 0.6;
        }
    }
    return vec4f(c, 1.0);
}
