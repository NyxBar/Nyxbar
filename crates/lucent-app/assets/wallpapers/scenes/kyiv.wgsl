// Old Kyiv: golden domes on the hills above the Dnipro, boats going down the river.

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

fn ridge(x: f32, seed: f32, rough: f32) -> f32 {
    return (noise(vec2f(x * rough, seed)) - 0.5) + (noise(vec2f(x * rough * 2.7, seed + 9.0)) - 0.5) * 0.4 + (noise(vec2f(x * rough * 7.0, seed + 21.0)) - 0.5) * 0.12;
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

// Half the width of a helmet dome at `h` (0 foot .. 1 tip), for a foot of half-width 1.
fn dome_side(h: f32) -> f32 {
    let bulb = sqrt(max(1.0 - pow(max(h - 0.22, 0.0) / 0.62, 2.0), 0.0)) * (1.0 + 0.13 * sin(clamp(h / 0.5, 0.0, 1.0) * 3.1416));
    return mix(bulb, 0.1 * (1.0 - smoothstep(0.8, 1.0, h)) + 0.02, smoothstep(0.6, 0.86, h));
}

fn glow_gold(u: f32, h: f32, t: f32, k: f32) -> vec3f {
    let shade = sqrt(max(1.0 - u * u, 0.0));
    var c = mix(vec3f(0.5, 0.25, 0.06), vec3f(0.98, 0.68, 0.17), shade * smoothstep(0.95, -0.5, u));
    // Ribs, and a light that slides across with the morning.
    c *= 0.9 + 0.1 * cos(asin(clamp(u, -1.0, 1.0)) * 14.0);
    let at = -0.42 + 0.14 * sin(t * 0.25 + k);
    c += vec3f(1.0, 0.9, 0.6) * exp(-pow((u - at) / 0.13, 2.0)) * 0.75 * smoothstep(0.0, 0.2, h) * smoothstep(0.9, 0.5, h);
    return c;
}

// A drum with its dome and cross. `w`: half the drum's width, `y0`..`y1`: the drum.
fn dome(c0: vec3f, p: vec2f, x: f32, y0: f32, y1: f32, w: f32, t: f32, k: f32) -> vec3f {
    var c = c0;
    let q = p - vec2f(x, 0.0);
    if abs(q.x) > w * 1.3 + 0.025 || p.y < y0 || p.y > y1 + w * 3.1 + 0.025 { return c; }
    let lit = smoothstep(w, -w, q.x);
    var wall = mix(vec3f(0.6, 0.55, 0.68), vec3f(1.0, 0.94, 0.84), lit);
    let slot = box(vec2f(abs(q.x) - w * 0.42, q.y - (y0 + (y1 - y0) * 0.55)), vec2f(w * 0.12, (y1 - y0) * 0.26)) - w * 0.04;
    wall = mix(wall, vec3f(0.2, 0.17, 0.3), fill(slot));
    wall = mix(wall, vec3f(0.8, 0.58, 0.32), step(abs(q.y - y1 + 0.004), 0.004));
    c = mix(c, wall, fill(box(q - vec2f(0.0, (y0 + y1) * 0.5), vec2f(w, (y1 - y0) * 0.5))));
    let tall = w * 2.15;
    let h = (q.y - y1) / tall;
    if h > 0.0 && h < 1.0 {
        let side = dome_side(h) * w * 1.12;
        c = mix(c, glow_gold(q.x / max(side, 0.0001), h, t, k), fill(abs(q.x) - side));
    }
    let top = y1 + tall;
    let cross_d = min(box(q - vec2f(0.0, top + w * 0.36), vec2f(0.0013, w * 0.42)), box(q - vec2f(0.0, top + w * 0.45), vec2f(w * 0.2, 0.0013)));
    c = mix(c, vec3f(1.0, 0.8, 0.35), fill(cross_d));
    c += vec3f(1.0, 0.8, 0.4) * exp(-length(q - vec2f(0.0, top + w * 0.45)) * 130.0) * (0.35 + 0.25 * sin(t * 1.1 + k * 2.0));
    return c;
}

fn white_wall(c: vec3f, p: vec2f, at: vec2f, half: vec2f, arches: f32) -> vec3f {
    let q = p - at;
    let d = box(q, half);
    if d > 0.02 { return c; }
    var wall = mix(vec3f(0.97, 0.89, 0.8), vec3f(0.72, 0.65, 0.74), smoothstep(-half.x, half.x, q.x));
    wall = mix(wall, vec3f(0.62, 0.54, 0.66), smoothstep(0.0, -half.y, q.y) * 0.5);
    let u = (fract((q.x + half.x) / (2.0 * half.x) * arches) - 0.5) * 2.0 * half.x / arches;
    let w = half.x / arches;
    let win = max(box(vec2f(u, q.y + half.y * 0.1), vec2f(w * 0.28, half.y * 0.36)), -1.0);
    let cap = length(vec2f(u, q.y - half.y * 0.26)) - w * 0.28;
    wall = mix(wall, vec3f(0.27, 0.22, 0.36), fill(min(win, cap)));
    wall = mix(wall, vec3f(0.92, 0.75, 0.5), step(half.y - 0.006, q.y));
    wall *= 1.0 - 0.14 * fill(abs(abs(u) - w * 0.93) - 0.0015);
    return mix(c, wall, fill(d));
}

fn cathedral(c0: vec3f, p0: vec2f, t: f32) -> vec3f {
    let p = p0;
    var c = c0;
    c = dome(c, p, -0.135, 0.08, 0.125, 0.0235, t, 1.0);
    c = dome(c, p, 0.135, 0.08, 0.125, 0.0235, t, 2.0);
    c = dome(c, p, -0.072, 0.1, 0.16, 0.029, t, 3.0);
    c = dome(c, p, 0.072, 0.1, 0.16, 0.029, t, 4.0);
    c = dome(c, p, 0.0, 0.1, 0.2, 0.045, t, 5.0);
    c = white_wall(c, p, vec2f(0.0, 0.035), vec2f(0.172, 0.052), 9.0);
    c = white_wall(c, p, vec2f(0.0, 0.06), vec2f(0.078, 0.052), 3.0);
    return c;
}

fn bell_tower(c0: vec3f, p: vec2f, t: f32) -> vec3f {
    var c = dome(c0, p, 0.0, 0.2, 0.225, 0.02, t, 7.0);
    c = white_wall(c, p, vec2f(0.0, 0.17), vec2f(0.026, 0.034), 1.0);
    c = white_wall(c, p, vec2f(0.0, 0.1), vec2f(0.033, 0.04), 1.0);
    c = white_wall(c, p, vec2f(0.0, 0.01), vec2f(0.041, 0.055), 2.0);
    return c;
}

fn trees(p: vec2f, h: f32, seed: f32) -> f32 {
    if p.y > h + 0.045 { return 0.0; }
    if p.y < h { return 1.0; }
    let x = p.x * 34.0 + seed;
    let k = floor(x);
    let top = 0.018 * hash(vec2f(k, seed)) + 0.014 * sqrt(max(1.0 - pow((fract(x) - 0.5) * 2.0, 2.0), 0.0)) + 0.006 * noise(p * vec2f(160.0, 40.0));
    return fill(p.y - h - top);
}

fn palisade(c: vec3f, p: vec2f, h: f32) -> vec3f {
    let u = fract(p.x * 120.0) - 0.5;
    let top = h + 0.021 + 0.005 * (1.0 - abs(u) * 2.0);
    return mix(c, mix(vec3f(0.45, 0.28, 0.2), vec3f(0.26, 0.15, 0.16), abs(u) * 1.8), fill(p.y - top) * step(h - 0.02, p.y));
}

fn boat(c0: vec3f, p0: vec2f, t: f32, k: f32) -> vec3f {
    var c = c0;
    if abs(p0.x) > 0.115 || abs(p0.y - 0.06) > 0.09 { return c; }
    let p = turn(p0 - vec2f(0.0, 0.003 * sin(t * 1.1 + k)), 0.02 * sin(t * 0.8 + k * 2.0));
    let keel = 0.018 * pow(abs(p.x) / 0.085, 2.6);
    let hull = max(max(abs(p.x) - 0.09, p.y - 0.016 - keel), 0.004 + keel * 0.9 - p.y - 0.004);
    c = mix(c, mix(vec3f(0.22, 0.11, 0.1), vec3f(0.5, 0.28, 0.16), smoothstep(0.0, 0.03, p.y)), fill(hull));
    c = mix(c, vec3f(0.25, 0.14, 0.12), fill(box(p - vec2f(0.0, 0.07), vec2f(0.0018, 0.066))));
    let belly = 0.013 * sin(clamp((p.y - 0.04) / 0.085, 0.0, 1.0) * 3.1416) * (1.0 + 0.2 * sin(t * 1.3 + k));
    let sail = max(abs(p.x - belly * 0.7) - 0.04 - belly * 0.4, max(p.y - 0.128, 0.04 - p.y));
    let stripe = step(0.5, fract((p.x - belly * 0.7) / 0.027 + 0.25));
    c = mix(c, mix(vec3f(0.97, 0.88, 0.72), vec3f(0.74, 0.2, 0.18), stripe) * (0.8 + 0.2 * smoothstep(0.04, -0.03, p.x)), fill(sail));
    for (var i = 0; i < 4; i++) {
        let x = -0.055 + 0.034 * f32(i);
        let swing = 0.35 * sin(t * 1.5 + k);
        c = mix(c, vec3f(0.28, 0.15, 0.12), fill(seg(p, vec2f(x, 0.014), vec2f(x - 0.018 - 0.014 * swing, -0.013)) - 0.0012));
        c = mix(c, vec3f(0.2, 0.11, 0.14), fill(min(length(p - vec2f(x + 0.004, 0.033)) - 0.0052, box(p - vec2f(x + 0.004, 0.022), vec2f(0.0048, 0.007)))));
    }
    return c;
}

fn shore_scene(p: vec2f, t: f32) -> vec3f {
    let up = clamp((p.y + 0.18) / 0.68, 0.0, 1.0);
    var c = mix(vec3f(1.0, 0.82, 0.58), vec3f(0.98, 0.66, 0.5), smoothstep(0.0, 0.3, up));
    c = mix(c, vec3f(0.5, 0.56, 0.74), smoothstep(0.25, 0.65, up));
    c = mix(c, vec3f(0.24, 0.36, 0.62), smoothstep(0.6, 1.0, up));
    let sun = length(p - vec2f(-0.62, 0.02));
    c += vec3f(1.0, 0.62, 0.28) * (exp(-sun * 3.2) * 0.5 + exp(-sun * 15.0) * 0.5);
    c = mix(c, vec3f(1.0, 0.97, 0.82), fill(sun - 0.045));
    for (var i = 0; i < 4; i++) {
        let k = f32(i);
        let y = 0.12 + 0.095 * k;
        if abs(p.y - y) > 0.18 { continue; }
        let n = fbm(vec2f(p.x * 1.7 + k * 4.0 + t * 0.008 * (1.0 + k), (p.y - y) * 8.0 + k)) - 0.41 - abs(p.y - y) * 3.2;
        c = mix(c, mix(vec3f(1.0, 0.8, 0.62), vec3f(0.68, 0.52, 0.66), clamp((y - p.y) * 14.0 + 0.5, 0.0, 1.0)), clamp(n * 9.0, 0.0, 0.8));
    }
    // The far bank.
    let h0 = -0.105 + 0.05 * ridge(p.x, 4.0, 1.6);
    c = mix(c, mix(vec3f(0.66, 0.56, 0.7), vec3f(0.95, 0.74, 0.62), smoothstep(h0, h0 - 0.06, p.y)), fill(p.y - h0));
    c = mix(c, vec3f(0.23, 0.2, 0.34), birds(p - vec2f(0.0, 0.3), t));
    // Second church, then the main hill with its wooden wall.
    let h1 = -0.045 + 0.055 * sin(p.x * 2.4 + 0.5) * 0.7 + 0.02 * noise(vec2f(p.x * 6.0, 3.0));
    if p.y > h1 - 0.02 && p.y < 0.2 && abs(p.x - 0.66) < 0.09 {
    let far = (p - vec2f(0.66, -0.015)) * 1.7;
    var f = dome(c, far, -0.05, 0.06, 0.1, 0.02, t, 8.0);
    f = dome(f, far, 0.05, 0.06, 0.1, 0.02, t, 9.0);
    f = dome(f, far, 0.0, 0.07, 0.135, 0.031, t, 10.0);
    f = white_wall(f, far, vec2f(0.0, 0.02), vec2f(0.078, 0.048), 4.0);
    c = f;
    }
    c = mix(c, mix(vec3f(0.34, 0.37, 0.36), vec3f(0.6, 0.46, 0.46), smoothstep(h1, h1 - 0.12, p.y)), trees(p, h1, 3.0));
    let hill = -0.012 - 0.3 * pow(abs(p.x - 0.06), 2.1) + 0.012 * noise(vec2f(p.x * 8.0, 7.0));
    c = bell_tower(c, p - vec2f(-0.225, 0.008), t);
    c = cathedral(c, p - vec2f(0.06, 0.005), t);
    c = palisade(c, p, hill - 0.012);
    let g = trees(p - vec2f(0.0, -0.035), hill, 8.0);
    c = mix(c, mix(vec3f(0.16, 0.25, 0.22), vec3f(0.42, 0.32, 0.3), smoothstep(hill, hill - 0.16, p.y) + 0.25 * noise(p * 50.0) - 0.12), g);
    // Houses under the hill, smoke from their roofs.
    for (var i = 0; i < 9; i++) {
        let k = f32(i);
        let q = p - vec2f(-0.75 + 0.185 * k + 0.05 * sin(k * 5.0), -0.163 + 0.012 * sin(k * 2.0));
        let w = 0.024 + 0.008 * fract(k * 0.37);
        if q.x < -0.05 || q.x > 0.12 || q.y < -0.02 || q.y > 0.2 { continue; }
        c = mix(c, mix(vec3f(0.5, 0.34, 0.26), vec3f(0.32, 0.2, 0.2), step(0.0, q.x)), fill(box(q, vec2f(w, 0.013))));
        c = mix(c, vec3f(1.0, 0.75, 0.36), fill(box(q - vec2f(-w * 0.35, 0.0), vec2f(0.0032, 0.004))) * (0.8 + 0.2 * sin(t * 3.0 + k * 4.0)));
        let roof = max(abs(q.x) * 0.72 + q.y - 0.013 - w * 0.86, 0.012 - q.y);
        c = mix(c, mix(vec3f(0.72, 0.54, 0.32), vec3f(0.42, 0.28, 0.24), smoothstep(-0.01, 0.015, q.x)), fill(roof));
        let s = q - vec2f(w * 0.4, 0.035);
        if s.y > 0.0 && s.y < 0.16 {
            let bend = 0.02 * sin(s.y * 34.0 - t * 1.1 + k) * s.y * 8.0 + s.y * 0.25;
            let puff = smoothstep(0.006 + s.y * 0.1, 0.0, abs(s.x - bend)) * smoothstep(0.16, 0.0, s.y) * smoothstep(0.0, 0.01, s.y) * (0.5 + 0.5 * noise(vec2f(s.x * 60.0, s.y * 50.0 - t * 2.0)));
            c = mix(c, vec3f(1.0, 0.88, 0.8), puff * 0.5);
        }
    }
    c = mix(c, vec3f(0.36, 0.28, 0.27), step(p.y, -0.176 + 0.004 * noise(vec2f(p.x * 14.0, 1.0))));
    return c;
}

fn boats(c0: vec3f, p: vec2f, t: f32) -> vec3f {
    var c = c0;
    let run = piko.resolution.x / piko.resolution.y + 0.5;
    c = boat(c, (p - vec2f(fract(t * 0.008 + 0.28) * run - run * 0.5, -0.235)) * 1.35, t, 1.0);
    c = boat(c, (p - vec2f(fract(t * 0.011 + 0.72) * run - run * 0.5, -0.31)) * 0.9, t, 2.0);
    return c;
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let p = screen_point(frag_coord);
    let t = piko.time * piko_props.speed;
    let line = -0.18;
    var c: vec3f;
    if p.y > line {
        c = shore_scene(p, t);
    } else {
        let deep = line - p.y;
        let shake = (noise(vec2f(p.x * 5.0 - t * 0.12, p.y * 80.0 - t * 0.8)) - 0.5) * (0.01 + deep * 0.16) + sin(p.y * 210.0 + t * 1.5) * 0.0014;
        c = mix(shore_scene(vec2f(p.x + shake, line + deep * 1.05 + abs(shake) * 0.4), t), vec3f(0.5, 0.5, 0.66), 0.22 + 0.4 * smoothstep(0.0, 0.32, deep));
        let path = exp(-pow((p.x + 0.62) / (0.05 + deep * 0.45), 2.0));
        c += vec3f(1.0, 0.72, 0.4) * step(0.66, noise(vec2f(p.x * 12.0, p.y * 120.0 - t * 1.1))) * path * 0.75;
        c = mix(c, vec3f(1.0, 0.85, 0.74), step(0.83, noise(vec2f(p.x * 6.0 + t * 0.1, p.y * 100.0 - t * 0.6))) * 0.22);
    }
    c = boats(c, p, t);
    // Morning mist on the river.
    if abs(p.y + 0.18) < 0.16 {
        let mist = fbm(vec2f(p.x * 2.4 - t * 0.035, p.y * 12.0)) * exp(-pow((p.y + 0.18) * 15.0, 2.0));
        c = mix(c, vec3f(1.0, 0.88, 0.78), clamp(mist * 1.1, 0.0, 0.6));
    }
    return vec4f(c, 1.0);
}
