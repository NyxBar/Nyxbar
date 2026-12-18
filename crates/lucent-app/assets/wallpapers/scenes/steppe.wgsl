// Cossack steppe: a windmill turning over the wheat, a white cottage, sunflowers, cranes going south.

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

fn mill(c0: vec3f, p: vec2f, t: f32) -> vec3f {
    var c = c0;
    let dark = vec3f(0.17, 0.09, 0.12);
    // The body narrows upwards, in planks; a shingled cap.
    let half = mix(0.056, 0.036, clamp(p.y / 0.2, 0.0, 1.0));
    var plank = mix(vec3f(0.5, 0.28, 0.19), vec3f(0.25, 0.13, 0.15), smoothstep(-0.03, 0.04, p.x));
    plank *= 0.86 + 0.14 * step(0.12, fract(p.y * 62.0));
    c = mix(c, plank, fill(max(abs(p.x) - half, max(p.y - 0.2, -p.y))));
    c = mix(c, dark, fill(box(p - vec2f(0.0, 0.032), vec2f(0.012, 0.032))));
    let lit = fill(box(p - vec2f(-0.004, 0.125), vec2f(0.008, 0.01)));
    c = mix(c, vec3f(1.0, 0.75, 0.34) * (0.9 + 0.1 * sin(t * 6.0)), lit);
    let cap = max(abs(p.x) * 1.25 + (p.y - 0.2) - 0.066, 0.196 - p.y);
    c = mix(c, mix(vec3f(0.42, 0.22, 0.19), vec3f(0.2, 0.1, 0.14), smoothstep(-0.01, 0.01, p.x)), fill(cap));
    c = mix(c, dark, fill(seg(p, vec2f(0.04, 0.2), vec2f(0.13, 0.0)) - 0.0026));
    // Four sails: a spar, a lattice, cloth on part of it.
    let hub = p - vec2f(-0.006, 0.208);
    for (var i = 0; i < 4; i++) {
        let q = turn(hub, -t * 0.42 - 1.5708 * f32(i) - 0.35);
        c = mix(c, dark, fill(box(q - vec2f(0.0, 0.092), vec2f(0.0026, 0.096))));
        let s = q - vec2f(0.0135, 0.112);
        let frame = box(s, vec2f(0.0125, 0.073));
        if frame < 0.004 {
            let cells = min(abs(fract(s.y / 0.0147) - 0.5) * 0.0147, abs(fract(s.x / 0.0125) - 0.5) * 0.0125);
            let cloth = step(s.y, 0.03 + 0.02 * f32(i % 2));
            c = mix(c, mix(vec3f(0.98, 0.86, 0.66), vec3f(0.82, 0.6, 0.5), smoothstep(-0.01, 0.012, s.x)), fill(frame) * cloth * 0.94);
            c = mix(c, dark, fill(max(frame, cells - 0.0008)) * (1.0 - 0.55 * cloth));
            c = mix(c, dark, fill(abs(frame) - 0.001));
        }
    }
    return mix(c, dark, fill(length(hub) - 0.0085));
}

fn cottage(c0: vec3f, p: vec2f, t: f32) -> vec3f {
    var c = c0;
    // Smoke first, behind the roof.
    let s = p - vec2f(0.05, 0.115);
    if s.y > 0.0 && s.y < 0.28 {
        let bend = s.y * 0.5 + 0.03 * sin(s.y * 20.0 - t * 0.9) * s.y * 5.0;
        let puff = smoothstep(0.009 + s.y * 0.13, 0.0, abs(s.x - bend)) * smoothstep(0.28, 0.02, s.y) * (0.45 + 0.55 * noise(vec2f(s.x * 40.0, s.y * 34.0 - t * 1.6)));
        c = mix(c, vec3f(1.0, 0.85, 0.76), puff * 0.6);
    }
    c = mix(c, vec3f(0.94, 0.8, 0.7), fill(box(p - vec2f(0.05, 0.098), vec2f(0.009, 0.02))));
    let wall = mix(vec3f(1.0, 0.91, 0.79), vec3f(0.78, 0.63, 0.66), smoothstep(-0.07, 0.08, p.x));
    c = mix(c, wall, fill(box(p - vec2f(0.0, 0.027), vec2f(0.082, 0.029))));
    c = mix(c, vec3f(0.36, 0.5, 0.72), fill(box(p - vec2f(0.0, 0.003), vec2f(0.083, 0.005))));
    c = mix(c, vec3f(0.45, 0.24, 0.17), fill(box(p - vec2f(0.004, 0.023), vec2f(0.0105, 0.022))));
    for (var i = 0; i < 2; i++) {
        let q = p - vec2f(-0.046 + 0.096 * f32(i), 0.03);
        c = mix(c, vec3f(0.33, 0.48, 0.72), fill(box(q, vec2f(0.0185, 0.0115))));
        c = mix(c, mix(vec3f(1.0, 0.79, 0.4), vec3f(0.5, 0.27, 0.2), fill(min(abs(q.x), abs(q.y)) - 0.0008)), fill(box(q, vec2f(0.0098, 0.0098))));
    }
    // Thatch, combed, hanging over the walls.
    let roof = max(max(abs(p.x) - 0.102 + (p.y - 0.048) * 0.62, p.y - 0.112 + 0.004 * noise(vec2f(p.x * 60.0, 1.0))), 0.048 - p.y - 0.004 * noise(vec2f(p.x * 130.0, 2.0)));
    let straw = 0.75 + 0.25 * noise(vec2f(p.x * 170.0 + p.y * 30.0, p.y * 14.0));
    return mix(c, mix(vec3f(0.93, 0.67, 0.34), vec3f(0.5, 0.31, 0.26), smoothstep(-0.07, 0.09, p.x + (p.y - 0.05) * 0.5)) * straw, fill(roof));
}

fn sunflower(c0: vec3f, p: vec2f, t: f32, k: f32) -> vec3f {
    var c = c0;
    let lean = 0.012 * sin(t * 1.1 + k * 2.1) + 0.006;
    let y = clamp(p.y / 0.26, 0.0, 1.0);
    c = mix(c, vec3f(0.13, 0.25, 0.12), fill(abs(p.x - lean * y * y) - 0.0036) * step(p.y, 0.25) * step(-0.3, p.y));
    for (var i = 0; i < 4; i++) {
        let side = f32(i % 2) * 2.0 - 1.0;
        let q = turn(p - vec2f(lean * 0.3, 0.05 + 0.047 * f32(i)), side * (-0.55 + 0.08 * sin(t * 1.4 + f32(i) + k)));
        let leaf = length(vec2f(q.x * side - 0.03, q.y * 2.3)) - 0.028;
        c = mix(c, mix(vec3f(0.14, 0.3, 0.13), vec3f(0.35, 0.46, 0.17), step(0.0, q.y)), fill(leaf * 0.6));
    }
    let q = p - vec2f(lean, 0.262);
    let a = atan2(q.y, q.x) + 0.05 * sin(t + k);
    let r = length(q);
    let petal = 0.046 + 0.013 * abs(cos(a * 8.0)) ;
    let back = 0.048 + 0.011 * abs(sin(a * 8.0));
    c = mix(c, vec3f(0.84, 0.44, 0.06), fill(r - back));
    c = mix(c, mix(vec3f(1.0, 0.66, 0.1), vec3f(1.0, 0.84, 0.26), smoothstep(-0.02, 0.05, q.y - q.x)), fill(r - petal));
    let seeds = 0.5 + 0.5 * step(0.5, fract(a * 2.55 + r * 130.0));
    return mix(c, mix(vec3f(0.2, 0.09, 0.06), vec3f(0.42, 0.22, 0.1), seeds * 0.55), fill(r - 0.025));
}

// A wedge of cranes.
fn cranes(p: vec2f, t: f32) -> f32 {
    var a = 0.0;
    for (var i = 0; i < 9; i++) {
        let k = f32(i) - 4.0;
        let q = (p - vec2f(-abs(k) * 0.034, k * 0.0185 - abs(k) * 0.004 + 0.003 * sin(t * 0.8 + k))) / 0.0155;
        let flap = 0.55 * sin(t * 3.2 + k * 0.6);
        let wing = abs(q.y - abs(q.x) * flap + q.x * q.x * 0.22 * flap) + 0.06 * abs(q.x);
        a = max(a, max(fill((wing - 0.12) * 0.0155) * step(abs(q.x), 1.0), fill((abs(q.y + q.x * 0.1) - 0.075) * 0.0155) * step(abs(q.x - 0.1), 0.62)));
    }
    return a;
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let p = screen_point(frag_coord);
    let t = piko.time * piko_props.speed;
    let up = clamp(p.y + 0.18, 0.0, 0.68) / 0.68;
    var c = mix(vec3f(1.0, 0.75, 0.3), vec3f(0.97, 0.42, 0.28), smoothstep(0.0, 0.3, up));
    c = mix(c, vec3f(0.55, 0.22, 0.42), smoothstep(0.25, 0.62, up));
    c = mix(c, vec3f(0.17, 0.13, 0.36), smoothstep(0.55, 1.0, up));
    c += vec3f(1.0, 0.9, 0.8) * stars(p, 26.0, 0.72, t) * smoothstep(0.6, 1.0, up);
    let o = vec2f(-0.3, -0.04);
    let sun = length(p - o);
    let a = atan2(p.y - o.y, p.x - o.x);
    c += vec3f(1.0, 0.55, 0.2) * exp(-sun * 3.4) * (0.55 + 0.3 * noise(vec2f(a * 6.0 + t * 0.05, 1.0)));
    c = mix(c, mix(vec3f(1.0, 0.93, 0.62), vec3f(1.0, 0.72, 0.3), smoothstep(0.1, -0.1, p.y - o.y)), fill(sun - 0.105));
    for (var i = 0; i < 5; i++) {
        let k = f32(i);
        let y = 0.05 + 0.083 * k;
        let n = fbm(vec2f(p.x * (1.5 + 0.1 * k) + k * 6.0 + t * 0.011 * (1.0 + 0.4 * k), (p.y - y) * 12.0)) - 0.4 - abs(p.y - y) * 4.4;
        let under = clamp((y - p.y) * 20.0 + 0.55, 0.0, 1.0);
        c = mix(c, mix(vec3f(0.46, 0.19, 0.36), vec3f(1.0, 0.6, 0.32), under) * (1.1 - 0.1 * k), clamp(n * 15.0, 0.0, 0.92));
    }
    c = mix(c, vec3f(0.2, 0.08, 0.17), cranes(p - vec2f(fract(t * 0.009 + 0.5) * 2.4 - 1.2, 0.26), t));
    // Barrows on the skyline, a row of poplars.
    let h0 = -0.145 + 0.03 * ridge(p.x, 6.0, 1.5) + 0.032 * exp(-pow((p.x + 0.66) * 11.0, 2.0)) + 0.02 * exp(-pow((p.x - 0.07) * 14.0, 2.0));
    c = mix(c, mix(vec3f(0.55, 0.24, 0.3), vec3f(0.93, 0.5, 0.3), smoothstep(h0, h0 - 0.06, p.y)), fill(p.y - h0));
    for (var i = 0; i < 8; i++) {
        let k = f32(i);
        let q = p - vec2f(0.6 + 0.052 * k, -0.165);
        let tall = 0.1 + 0.032 * fract(k * 0.618);
        let bend = 0.006 * sin(t * 0.9 + k) * q.y / tall;
        let wide = 0.0135 * sin(clamp(q.y / tall, 0.0, 1.0) * 2.7 + 0.25) + 0.004 * noise(vec2f(q.y * 120.0, k));
        c = mix(c, mix(vec3f(0.33, 0.2, 0.2), vec3f(0.13, 0.1, 0.16), smoothstep(-0.008, 0.006, q.x)), fill(max(abs(q.x - bend) - wide, max(q.y - tall, -q.y))));
    }
    c = mill(c, (p - vec2f(0.3, -0.175)) * 0.82, t);
    c = cottage(c, (p - vec2f(-0.6, -0.2)) * 0.95, t);
    // Wheat: gusts roll over it in bands of light.
    let h1 = -0.178 + 0.016 * ridge(p.x + 4.0, 2.0, 1.4);
    let gust = smoothstep(0.15, 0.85, fbm(vec2f(p.x * 3.4 - t * 0.6, p.y * 13.0 + t * 0.2)) * 1.1);
    c = mix(c, mix(vec3f(0.77, 0.4, 0.17), vec3f(1.0, 0.74, 0.31), gust), blades(p, h1, 0.016, 190.0, t, 1.0));
    c = mix(c, mix(vec3f(0.67, 0.32, 0.14), vec3f(0.98, 0.66, 0.25), gust), blades(p, h1 - 0.055, 0.035, 110.0, t, 2.0));
    c = mix(c, mix(vec3f(0.52, 0.22, 0.12), vec3f(0.91, 0.54, 0.19), gust), blades(p, h1 - 0.13, 0.062, 66.0, t, 3.0));
    // Ears of wheat up close.
    for (var i = 0; i < 2; i++) {
        let k = f32(i);
        let dense = 24.0 - 7.0 * k;
        let x = p.x * dense + 3.0 * k;
        for (var j = -1; j <= 1; j++) {
            let cell = floor(x) + f32(j);
            let h = hash(vec2f(cell, 4.0 + k));
            let tall = -0.5 + (0.13 - 0.045 * k) + 0.06 * h;
            let foot = (cell + 0.5 + (h - 0.5) * 0.6) / dense - 3.0 * k / dense;
            let sway = (0.028 * sin(t * 1.25 + foot * 5.0) + 0.014 * sin(t * 2.2 + foot * 13.0) + 0.016) * pow(clamp((p.y + 0.5) / 0.16, 0.0, 1.2), 2.0);
            let q = p - vec2f(foot + sway, tall);
            let tone = mix(vec3f(0.36, 0.14, 0.1), vec3f(0.6, 0.29, 0.12), h) * (1.0 - 0.35 * k);
            c = mix(c, tone, fill(abs(q.x) - 0.0013) * step(q.y, 0.0));
            let grain = length(vec2f(q.x * 5.2 + 0.5 * (abs(fract(q.y * 125.0) - 0.5) - 0.25) * 0.05, q.y - 0.023)) - 0.027;
            c = mix(c, mix(tone * 1.2, vec3f(1.0, 0.68, 0.28), step(q.x, 0.0) * 0.75 * (1.0 - 0.5 * k)), fill(grain * 0.4));
        }
    }
    c = sunflower(c, (p - vec2f(0.63, -0.5)) * 0.95, t, 1.0);
    c = sunflower(c, (p - vec2f(0.79, -0.5)) * 1.3, t, 2.0);
    c = sunflower(c, (p - vec2f(0.49, -0.5)) * 1.5, t, 3.0);
    return vec4f(c, 1.0);
}
