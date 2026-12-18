// Ancient Egypt: pyramids at dusk, a caravan crossing the dunes, sand running before the wind.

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

fn stars(p: vec2f, scale: f32, rare: f32, t: f32) -> f32 {
    let g = p * scale;
    let c = floor(g);
    let h = hash(c + 4.7);
    let at = vec2f(hash(c + 1.1), hash(c + 7.3)) * 0.8 + 0.1;
    let d = length(fract(g) - at);
    return step(rare, h) * smoothstep(0.1 * h, 0.0, d) * (0.6 + 0.4 * sin(t * (0.6 + h * 2.0) + h * 80.0));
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

fn pyramid(c0: vec3f, p: vec2f, x: f32, base: f32, tall: f32, haze: f32, t: f32) -> vec3f {
    let q = p - vec2f(x, base);
    if q.y < 0.0 || q.y > tall + 0.01 || abs(q.x) > tall * 0.82 { return c0; }
    let side = tall * 0.8;
    let d = max(abs(q.x) * 0.78 + q.y * 0.62 - tall * 0.62, -q.y);
    // The edge between the lit and the dark face leans away from the sun.
    let edge = 0.22 * side * (1.0 - q.y / tall);
    let course = q.y * 95.0 / (0.6 + tall);
    let brick = 0.94 + 0.06 * step(0.16, fract(course)) - 0.05 * hash(vec2f(floor(q.x * 70.0 + floor(course) * 0.5), floor(course)));
    var lit = mix(vec3f(1.0, 0.72, 0.4), vec3f(0.93, 0.52, 0.3), clamp(q.y / tall, 0.0, 1.0));
    var dark = mix(vec3f(0.5, 0.24, 0.3), vec3f(0.36, 0.17, 0.29), clamp(q.y / tall, 0.0, 1.0));
    var c = mix(lit, dark, smoothstep(-0.0015, 0.0015, q.x - edge)) * brick;
    // Smooth casing left near the top, and a gilded point.
    c = mix(c, mix(vec3f(1.0, 0.86, 0.62), vec3f(0.56, 0.31, 0.36), step(edge, q.x)), smoothstep(0.0, 0.004, q.y - tall * 0.8 - 0.008 * noise(vec2f(q.x * 90.0, 2.0))));
    c = mix(c, vec3f(1.0, 0.83, 0.4) * (1.0 + 0.5 * sin(t * 0.9)), smoothstep(0.0, 0.002, q.y - tall * 0.955));
    c = mix(c, vec3f(0.97, 0.62, 0.42), haze + 0.4 * smoothstep(0.35, 0.0, q.y / tall) * (0.4 + haze));
    return mix(c0, c, fill(d));
}

fn camel(p0: vec2f, t: f32, k: f32, rider: f32) -> f32 {
    let step_t = t * 2.1 + k * 1.9;
    let p = p0 - vec2f(0.0, 0.0012 * sin(step_t * 2.0));
    var d = length((p - vec2f(0.0, 0.047)) * vec2f(0.5, 1.0)) - 0.0135;
    d = min(d, length((p - vec2f(-0.002, 0.0605)) * vec2f(0.8, 1.0)) - 0.0105);
    // Neck and head nod as it walks.
    let nod = 0.0016 * sin(step_t * 2.0 + 0.6);
    d = min(d, seg(p, vec2f(0.022, 0.046), vec2f(0.036, 0.048)) - 0.0056);
    d = min(d, seg(p, vec2f(0.036, 0.047), vec2f(0.045, 0.072 + nod)) - 0.0038);
    d = min(d, seg(p, vec2f(0.044, 0.074 + nod), vec2f(0.0555, 0.071 + nod)) - 0.0036);
    d = min(d, seg(p, vec2f(-0.026, 0.049), vec2f(-0.0315, 0.036)) - 0.0012);
    // Legs in pairs, knee and foot.
    for (var i = 0; i < 4; i++) {
        let f = f32(i);
        let hip = vec2f(select(-0.019, 0.019, i % 2 == 0) + 0.002 * step(1.5, f), 0.04);
        let swing = sin(step_t + select(0.0, 3.1416, i == 1 || i == 2) + 0.5 * step(1.5, f));
        let lift = max(cos(step_t + select(0.0, 3.1416, i == 1 || i == 2) + 0.5 * step(1.5, f)), 0.0);
        let foot = vec2f(hip.x + 0.011 * swing, 0.0035 * lift);
        let knee = mix(hip, foot, 0.5) + vec2f(0.003 * lift, 0.0);
        d = min(d, min(seg(p, hip, knee) - 0.0031, seg(p, knee, foot) - 0.0021));
    }
    // A pack or a rider.
    if rider > 0.5 {
        d = min(d, min(seg(p, vec2f(-0.003, 0.069), vec2f(-0.002, 0.084)) - 0.006, length(p - vec2f(-0.001, 0.0965)) - 0.0052));
        d = min(d, seg(p, vec2f(-0.002, 0.083), vec2f(0.011, 0.073)) - 0.0021);
        d = min(d, seg(p, vec2f(-0.004, 0.096), vec2f(-0.0115 - 0.002 * sin(t * 3.0 + k), 0.086 + 0.002 * sin(t * 4.0 + k))) - 0.0026);
    } else {
        d = min(d, box(p - vec2f(-0.002, 0.064), vec2f(0.014, 0.0085)) - 0.002);
    }
    return d;
}

fn walker(p: vec2f, t: f32, k: f32) -> f32 {
    let s = sin(t * 3.0 + k);
    var d = max(abs(p.x) - 0.0045 - 0.004 * smoothstep(0.034, 0.006, p.y), max(p.y - 0.037, 0.006 - p.y));
    d = min(d, length(p - vec2f(0.0005, 0.0425)) - 0.0046);
    d = min(d, min(seg(p, vec2f(0.0, 0.012), vec2f(0.0055 * s, 0.0)), seg(p, vec2f(0.0, 0.012), vec2f(-0.0055 * s, 0.0))) - 0.0014);
    return min(d, min(seg(p, vec2f(0.002, 0.031), vec2f(0.0105, 0.025)) - 0.0014, seg(p, vec2f(0.0105, 0.05), vec2f(0.0105 - 0.002 * s, 0.0)) - 0.0008));
}

fn palm(c0: vec3f, p: vec2f, tall: f32, t: f32, k: f32) -> vec3f {
    if abs(p.x - 0.05 * tall) > 0.14 || p.y > tall + 0.11 { return c0; }
    let y = clamp(p.y / tall, 0.0, 1.0);
    let sway = 0.006 * sin(t * 0.9 + k);
    let trunk = abs(p.x - (0.1 * tall + sway) * y * y) - 0.0048 * (1.25 - 0.5 * y) - 0.0012 * abs(fract(p.y * 90.0) - 0.5);
    let ink = vec3f(0.16, 0.07, 0.14);
    var c = mix(c0, ink, fill(max(trunk, max(p.y - tall, -p.y - 0.1))));
    let q = p - vec2f(0.1 * tall + sway, tall);
    if p.y < tall - 0.12 { return c; }
    for (var i = 0; i < 9; i++) {
        let a = -0.75 + 0.585 * f32(i) + 0.07 * sin(t * 1.3 + f32(i) * 1.7 + k);
        let dir = vec2f(cos(a), sin(a) * 0.75 + 0.22);
        let long = 0.085 * (0.85 + 0.25 * fract(f32(i) * 0.618));
        let u = clamp(dot(q, dir) / (long * dot(dir, dir)), 0.0, 1.0);
        let on = dir * long * u - vec2f(0.0, 0.055 * u * u);
        let leaf = length(q - on) - 0.0075 * sin(u * 2.7 + 0.3) * (0.55 + 0.45 * step(0.35, fract(u * 15.0 + 0.2 * f32(i))));
        c = mix(c, mix(ink, vec3f(0.42, 0.2, 0.18), step(0.0, q.y - on.y) * 0.5), fill(leaf));
    }
    return c;
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let p = screen_point(frag_coord);
    let t = piko.time * piko_props.speed;
    let up = clamp((p.y + 0.12) / 0.62, 0.0, 1.0);
    var c = mix(vec3f(1.0, 0.77, 0.42), vec3f(0.98, 0.5, 0.33), smoothstep(0.0, 0.3, up));
    c = mix(c, vec3f(0.62, 0.28, 0.46), smoothstep(0.25, 0.62, up));
    c = mix(c, vec3f(0.14, 0.13, 0.38), smoothstep(0.55, 1.0, up));
    c += vec3f(1.0, 0.95, 0.85) * (stars(p, 21.0, 0.6, t) + 0.7 * stars(p + 7.0, 44.0, 0.66, t)) * smoothstep(0.45, 0.95, up);
    let o = vec2f(-0.42, 0.03);
    let sun = length(p - o);
    c += vec3f(1.0, 0.5, 0.18) * exp(-sun * 3.6) * 0.6;
    c = mix(c, mix(vec3f(1.0, 0.95, 0.7), vec3f(1.0, 0.66, 0.3), smoothstep(0.11, -0.12, p.y - o.y)), fill(sun - 0.12));
    for (var i = 0; i < 3; i++) {
        let k = f32(i);
        let y = 0.06 + 0.1 * k;
        if abs(p.y - y) > 0.1 { continue; }
        let n = fbm(vec2f(p.x * 1.1 + k * 6.0 + t * 0.01 * (1.0 + k), (p.y - y) * 17.0)) - 0.45 - abs(p.y - y) * 6.0;
        c = mix(c, mix(vec3f(0.95, 0.5, 0.36), vec3f(0.5, 0.22, 0.42), 0.5 * k), clamp(n * 12.0, 0.0, 0.75));
    }
    c = mix(c, vec3f(0.28, 0.11, 0.2), birds(p - vec2f(0.0, 0.27), t));
    c = pyramid(c, p, 0.7, -0.15, 0.17, 0.34, t);
    c = pyramid(c, p, -0.12, -0.16, 0.24, 0.2, t);
    c = pyramid(c, p, 0.34, -0.18, 0.4, 0.05, t);
    // Dunes: a lit slope, a crest, a slope in shadow, ripples blown over them.
    for (var i = 0; i < 4; i++) {
        let k = f32(i);
        let x = p.x * (1.0 + 0.16 * k) + 2.1 * k;
        let wave = x * (1.9 - 0.2 * k) + 0.5 * sin(x * 1.3 + k);
        let s = fract(wave);
        let crest = select((1.0 - s) / 0.36, s / 0.64, s < 0.64);
        let h = -0.17 - 0.068 * k - 0.012 * k * k + (0.026 + 0.012 * k) * smoothstep(0.0, 1.0, crest) * 1.6 + 0.0015 * noise(vec2f(p.x * 90.0, k));
        if p.y > h + 0.04 { continue; }
        let shade = smoothstep(0.615, 0.665, s + (h - p.y) * 1.5) * smoothstep(1.0, 0.8, s);
        let ripple = 0.5 + 0.5 * sin((p.y - h) * (330.0 - 46.0 * k) + 7.0 * noise(vec2f(p.x * 7.0, p.y * 18.0)) + p.x * 24.0);
        var sand = mix(vec3f(1.0, 0.71, 0.4), vec3f(0.87, 0.45, 0.25), k / 3.0);
        sand *= 0.93 + 0.07 * ripple;
        sand = mix(sand, mix(vec3f(0.6, 0.29, 0.31), vec3f(0.36, 0.15, 0.23), k / 3.0), shade * 0.88);
        sand = mix(sand, vec3f(1.0, 0.87, 0.6), smoothstep(0.004, 0.0, h - p.y) * (1.0 - shade));
        c = mix(c, sand, fill(p.y - h));
        // Sand lifting off the crest.
        let over = p.y - h;
        if over > 0.0 && over < 0.04 {
            c = mix(c, vec3f(1.0, 0.8, 0.52), smoothstep(0.45, 0.85, noise(vec2f(p.x * 16.0 - t * 3.2, over * 120.0))) * exp(-over * 115.0) * 0.55);
        }
        if i == 1 {
            // The caravan and its long shadows.
            let run = piko.resolution.x / piko.resolution.y + 1.4;
            let lead = fract(t * 0.0095 + 0.66) * run - run * 0.5 + 0.1;
            let ground = -0.3 + 0.012 * sin(p.x * 2.3 + 1.0);
            for (var j = 0; j < 6; j++) {
                let q = (p - vec2f(lead - 0.135 * f32(j), -0.3 + 0.012 * sin((lead - 0.135 * f32(j)) * 2.3 + 1.0))) * 1.25;
                if q.y > 0.115 || q.y < -0.08 || q.x < -0.06 || q.x > 0.21 { continue; }
                let who = camel(q, t, f32(j), f32(j % 3 == 0));
                if q.y < 0.0 { c = mix(c, vec3f(0.36, 0.14, 0.2), fill(camel(vec2f(q.x + q.y * 1.6, -q.y * 1.5), t, f32(j), f32(j % 3 == 0)) * 0.8) * 0.55); }
                c = mix(c, mix(vec3f(0.2, 0.08, 0.14), vec3f(0.94, 0.5, 0.26), smoothstep(-0.0022, 0.0, who) * step(q.x, 0.04) * 0.45), fill(who / 1.25));
                let w = (q - vec2f(0.078, 0.0)) * 1.05;
                if j % 2 == 0 { c = mix(c, vec3f(0.22, 0.09, 0.15), fill(walker(w, t, f32(j)) / 1.3)); }
            }
        }
    }
    c = palm(c, p - vec2f(-0.72, -0.43), 0.34, t, 1.0);
    c = palm(c, p - vec2f(-0.63, -0.46), 0.25, t, 2.5);
    c = palm(c, p - vec2f(-0.84, -0.45), 0.21, t, 4.0);
    // Dust in the low light.
    c += vec3f(1.0, 0.6, 0.3) * fbm(vec2f(p.x * 2.0 - t * 0.14, p.y * 6.0)) * 0.13 * exp(-pow((p.y + 0.16) * 5.0, 2.0));
    return vec4f(c, 1.0);
}
