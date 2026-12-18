// Greek temple: braziers burning before the columns while the stars wheel round the pole, the sea below.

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

fn trails(p: vec2f, t: f32) -> vec3f {
    // Arcs about the pole: one star per cell of radius and angle, its trail fading behind it.
    let q = p - vec2f(-0.14, 0.3);
    let r = length(q);
    let a = atan2(q.y, q.x) / 6.2831853;
    var c = vec3f(0.0);
    for (var i = 0; i < 2; i++) {
        let k = f32(i);
        let rings = 46.0 + 44.0 * k;
        let n = floor(r * rings);
        let many = floor(3.0 + n * 0.55);
        let h = hash(vec2f(n, 3.0 + k));
        let u = fract(a - t * 0.0021 + h) * many;
        let cell = floor(u);
        let g = hash(vec2f(cell + n * 3.0, n + k * 50.0));
        let along = fract(u) / many * 6.2831853 * r;
        let off = (fract(r * rings) - 0.5) / rings;
        let trail = exp(-along * (5.5 + 5.0 * g)) * smoothstep(0.0, 0.0015, along);
        let w = 0.00075 + 0.0007 * g;
        c += mix(vec3f(0.6, 0.76, 1.0), vec3f(1.0, 0.87, 0.68), fract(g * 7.3)) * exp(-pow(off / w, 2.0)) * trail * step(0.3, g) * (0.4 + 0.9 * g);
        c += vec3f(1.0) * exp(-(pow(off / 0.0013, 2.0) + pow(along / 0.0016, 2.0))) * step(0.3, g) * 0.9;
    }
    return c;
}

fn marble(p: vec2f) -> f32 {
    let v = fbm(p * 13.0 + 2.5 * fbm(p * 7.0));
    return 0.9 + 0.1 * smoothstep(0.02, 0.1, abs(v - 0.47));
}

// The warm light of both braziers at a point.
fn firelight(p: vec2f, t: f32) -> f32 {
    let f1 = 0.85 + 0.15 * noise(vec2f(t * 4.3, 1.0)) + 0.06 * sin(t * 11.0);
    let f2 = 0.85 + 0.15 * noise(vec2f(t * 4.9, 5.0)) + 0.06 * sin(t * 9.0);
    return f1 * exp(-length((p - vec2f(-0.345, -0.07)) * vec2f(1.0, 0.8)) * 3.6) + f2 * exp(-length((p - vec2f(0.345, -0.07)) * vec2f(1.0, 0.8)) * 3.6);
}

fn temple(c0: vec3f, p: vec2f, t: f32) -> vec3f {
    var c = c0;
    let warm = firelight(p, t);
    let cold = vec3f(0.23, 0.28, 0.47);
    let tone = (cold + vec3f(1.0, 0.56, 0.24) * warm * 1.25) * marble(p);
    // Inside: dark, a glow on the statue at the back.
    c = mix(c, vec3f(0.045, 0.04, 0.1) + vec3f(0.9, 0.42, 0.13) * exp(-length((p - vec2f(0.0, -0.06)) * vec2f(1.0, 0.75)) * 7.5) * (0.55 + 0.08 * noise(vec2f(t * 3.0, 9.0))), fill(box(p - vec2f(0.0, -0.005), vec2f(0.285, 0.125))));
    let s = p - vec2f(0.0, -0.13);
    var statue = box(s - vec2f(0.0, 0.015), vec2f(0.026, 0.015));
    statue = min(statue, max(abs(s.x) - 0.011 - 0.009 * smoothstep(0.1, 0.03, s.y), max(s.y - 0.1, 0.03 - s.y)));
    statue = min(statue, length(s - vec2f(0.0, 0.119)) - 0.0095);
    statue = min(statue, min(seg(s, vec2f(0.011, 0.095), vec2f(0.028, 0.084)), seg(s, vec2f(-0.011, 0.095), vec2f(-0.021, 0.066))) - 0.0037);
    statue = min(statue, seg(s, vec2f(0.028, 0.145), vec2f(0.028, 0.03)) - 0.0013);
    statue = min(statue, length(s - vec2f(0.0, 0.1275)) - 0.0068);
    c = mix(c, mix(vec3f(0.55, 0.27, 0.12), vec3f(1.0, 0.76, 0.4), smoothstep(0.012, -0.014, abs(s.x))) * 0.85, fill(statue));
    // Eight columns, fluted, swelling a little; the middle two stand apart.
    for (var i = 0; i < 8; i++) {
        let k = f32(i) - 3.5;
        let x = k * 0.073 + sign(k) * 0.008;
        let v = clamp((p.y + 0.13) / 0.235, 0.0, 1.0);
        let half = mix(0.0178, 0.0142, v) + 0.0012 * sin(v * 3.1416);
        let u = (p.x - x) / half;
        if abs(u) < 1.7 {
            let round = sqrt(max(1.0 - u * u, 0.0));
            let flute = 0.83 + 0.17 * cos(asin(clamp(u, -1.0, 1.0)) * 17.0);
            let side = 0.5 + 0.5 * u * -sign(x);
            let rim = pow(1.0 - side, 1.5);
            c = mix(c, tone * (0.32 + 0.78 * round * mix(0.6, 1.1, rim)) * flute, fill(max(abs(p.x - x) - half, abs(p.y + 0.0125) - 0.1175)));
            c = mix(c, tone * 1.06, fill(box(p - vec2f(x, 0.1), vec2f(half + 0.0045, 0.0045)) - 0.0015));
            c = mix(c, tone * 1.14, fill(box(p - vec2f(x, 0.1085), vec2f(half + 0.008, 0.0035))));
        }
    }
    // Beam, frieze with its triple grooves, cornice, gable with figures in relief.
    c = mix(c, tone * 1.05, fill(box(p - vec2f(0.0, 0.1235), vec2f(0.3, 0.0115))));
    let tri = fract(p.x / 0.0403 + 0.5) - 0.5;
    let groove = step(abs(tri), 0.2) * (0.72 + 0.28 * step(0.3, abs(fract(tri * 7.5 + 0.5) - 0.5) * 2.0));
    c = mix(c, tone * mix(vec3f(0.62, 0.52, 0.74), vec3f(1.04), groove), fill(box(p - vec2f(0.0, 0.1475), vec2f(0.297, 0.0115))));
    c = mix(c, tone * 1.22, fill(box(p - vec2f(0.0, 0.1625), vec2f(0.315, 0.0038))));
    let gable = max(abs(p.x) * 0.262 + p.y - 0.2505, 0.1663 - p.y);
    let field = max(abs(p.x) * 0.262 + p.y - 0.2385, 0.1705 - p.y);
    c = mix(c, tone * 1.2, fill(gable));
    c = mix(c, tone * vec3f(0.52, 0.46, 0.72), fill(field));
    for (var i = 0; i < 9; i++) {
        let k = f32(i) - 4.0;
        let x = k * 0.0405;
        let tall = 0.056 * (1.0 - abs(k) / 5.4);
        let q = p - vec2f(x, 0.1705);
        var f = seg(q, vec2f(0.0, 0.0), vec2f(0.004 * sin(k * 2.0), tall * 0.72)) - 0.0046 * (0.5 + tall * 12.0);
        f = min(f, length(q - vec2f(0.004 * sin(k * 2.0), tall * 0.95)) - 0.0042);
        f = min(f, seg(q, vec2f(0.0, tall * 0.65), vec2f(0.013 * sign(k + 0.1), tall * (0.6 + 0.3 * sin(k * 4.0)))) - 0.0021);
        c = mix(c, tone * 1.25, fill(f) * step(field, 0.0));
    }
    for (var i = 0; i < 3; i++) {
        let q = p - vec2f((f32(i) - 1.0) * 0.307, select(0.1705, 0.25, i == 1));
        let a = atan2(q.y, q.x);
        c = mix(c, tone * 1.15, fill(length(q) - 0.017 * (0.55 + 0.45 * abs(cos(a * 3.0)))) * step(-0.002, q.y));
    }
    // Steps.
    for (var i = 0; i < 4; i++) {
        let k = f32(i);
        c = mix(c, tone * (1.1 - 0.09 * k) * (0.82 + 0.18 * step(0.25, fract((p.y + 0.13 + 0.0135 * k) / 0.0135))), fill(box(p - vec2f(0.0, -0.137 - 0.0135 * k), vec2f(0.318 + 0.016 * k, 0.0068))));
    }
    return c;
}

fn brazier(c0: vec3f, p: vec2f, t: f32, k: f32) -> vec3f {
    var c = c0;
    // Flames: noise rising through a narrowing shape.
    let y = p.y / 0.12;
    if y > -0.1 && y < 1.5 && abs(p.x) < 0.1 {
        let bend = 0.014 * sin(t * 3.1 + y * 4.0 + k) * y;
        let n = noise(vec2f((p.x - bend) * 46.0 + k * 7.0, p.y * 30.0 - t * 4.2)) * 0.62 + noise(vec2f((p.x - bend) * 95.0, p.y * 62.0 - t * 7.2 + k)) * 0.38;
        let shape = (1.0 - abs(p.x - bend) / (0.034 * (1.08 - 0.72 * y))) * smoothstep(-0.02, 0.08, y) - y * 0.62;
        let f = (shape + (n - 0.42) * 1.25) * step(0.0, p.y) - 2.0 * smoothstep(0.03, 0.045, abs(p.x - bend)) - step(p.y, 0.0);
        c = mix(c, vec3f(0.95, 0.3, 0.07), smoothstep(0.0, 0.16, f));
        c = mix(c, vec3f(1.0, 0.66, 0.18), smoothstep(0.17, 0.36, f));
        c = mix(c, vec3f(1.0, 0.95, 0.66), smoothstep(0.42, 0.68, f));
    }
    let bowl = max(length(vec2f(p.x, (p.y - 0.008) * 1.35)) - 0.041, p.y - 0.004);
    c = mix(c, mix(vec3f(0.52, 0.27, 0.12), vec3f(0.14, 0.08, 0.1), smoothstep(0.0, -0.03, p.y)), fill(bowl));
    c = mix(c, vec3f(0.75, 0.42, 0.17), fill(box(p - vec2f(0.0, 0.003), vec2f(0.044, 0.0026))));
    c = mix(c, vec3f(0.24, 0.13, 0.12), fill(min(box(p - vec2f(0.0, -0.062), vec2f(0.0052, 0.036)), box(p - vec2f(0.0, -0.099), vec2f(0.02, 0.0035)))));
    // Sparks.
    for (var i = 0; i < 7; i++) {
        let j = f32(i);
        let age = fract(t * (0.32 + 0.07 * fract(j * 0.4)) + j * 0.39);
        let at = vec2f(0.022 * sin(j * 5.0) + 0.03 * sin(age * 6.0 + j * 2.0) * age, 0.05 + 0.26 * age);
        c += vec3f(1.0, 0.6, 0.2) * smoothstep(0.0026, 0.0, length(p - at)) * (1.0 - age) * 1.6;
    }
    return c + vec3f(1.0, 0.46, 0.13) * exp(-length((p - vec2f(0.0, 0.04)) * vec2f(1.0, 0.8)) * 11.0) * 0.42 * (0.85 + 0.15 * noise(vec2f(t * 4.3, k)));
}

fn cypress(p: vec2f, tall: f32, t: f32, k: f32) -> f32 {
    let y = clamp(p.y / tall, 0.0, 1.0);
    let w = 0.15 * tall * pow(sin(clamp(y * 0.93 + 0.07, 0.0, 1.0) * 3.1416), 0.75) * (1.0 - 0.45 * y) + 0.005 * noise(vec2f(p.y * 90.0, k + sign(p.x)));
    return fill(max(abs(p.x - 0.012 * sin(t * 0.8 + k) * y * y) - w, max(p.y - tall, -p.y)));
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let p = screen_point(frag_coord);
    let t = piko.time * piko_props.speed;
    var c = mix(vec3f(0.3, 0.26, 0.5), vec3f(0.02, 0.03, 0.12), smoothstep(-0.2, 0.42, p.y));
    let w = turn(p, -0.5);
    c += vec3f(0.2, 0.2, 0.48) * pow(fbm(w * vec2f(2.6, 7.0) + 4.0), 2.0) * exp(-pow((w.y - 0.2) * 3.6, 2.0)) * 1.8;
    c += trails(p, t);
    // The sea at the horizon, islands, the path of a low moon.
    let sea = -0.135;
    let isle = sea + 0.06 * max(ridge(p.x, 11.0, 2.3), -0.06) * 1.1;
    c = mix(c, vec3f(0.13, 0.13, 0.29), fill(p.y - isle));
    if p.y < sea {
        let glint = step(0.72, noise(vec2f(p.x * 22.0, p.y * 230.0 - t * 1.3)));
        c = mix(vec3f(0.13, 0.15, 0.33), vec3f(0.05, 0.06, 0.17), smoothstep(sea, -0.4, p.y)) + vec3f(0.35, 0.42, 0.7) * glint * 0.35;
    }
    let hill = -0.183 - 0.19 * pow(max(abs(p.x) - 0.4, 0.0), 1.2) + 0.01 * noise(vec2f(p.x * 13.0, 2.0));
    for (var i = 0; i < 6; i++) {
        let k = f32(i);
        let side = select(-1.0, 1.0, i % 2 == 0);
        let x = side * (0.47 + 0.083 * floor(k * 0.5) + 0.02 * sin(k * 4.0));
        let tall = 0.27 - 0.03 * floor(k * 0.5) + 0.03 * sin(k * 3.0);
        let at = p - vec2f(x, -0.2 - 0.02 * floor(k * 0.5));
        let lit = exp(-length(p - vec2f(side * 0.345, -0.06)) * 7.0) * smoothstep(0.01, -0.03, at.x * side);
        c = mix(c, vec3f(0.03, 0.06, 0.1) + vec3f(0.75, 0.42, 0.16) * lit * (0.6 + 0.6 * noise(at * 70.0)), cypress(at, tall, t, k));
    }
    c = temple(c, p, t);
    let grass = blades(p, hill, 0.014, 120.0, t, 2.0);
    let warm = firelight(vec2f(p.x, -0.1 + (p.y + 0.18) * 0.7), t);
    var ground = mix(vec3f(0.08, 0.13, 0.15), vec3f(0.03, 0.05, 0.08), smoothstep(-0.18, -0.46, p.y)) * (0.75 + 0.5 * noise(p * vec2f(60.0, 90.0)));
    ground += vec3f(0.52, 0.42, 0.14) * warm * 0.34 * (0.7 + 0.6 * noise(p * vec2f(34.0, 80.0)));
    // A paved way up to the steps.
    let wide = 0.055 + (-0.19 - p.y) * 0.62;
    let deep = 1.0 / (0.06 + (-0.17 - p.y));
    let slab = vec2f(p.x / wide * 2.5, deep * 1.9);
    let cell = floor(vec2f(slab.x + 0.5 * (floor(slab.y) % 2.0), slab.y));
    let f = abs(fract(vec2f(slab.x + 0.5 * (floor(slab.y) % 2.0), slab.y)) - 0.5);
    let stone = (vec3f(0.22, 0.23, 0.34) + vec3f(1.0, 0.55, 0.22) * warm * 0.62) * (0.78 + 0.32 * hash(cell)) * (0.55 + 0.45 * smoothstep(0.5, 0.45, max(f.x, f.y)));
    ground = mix(ground, stone, fill(abs(p.x) - wide) * step(p.y, -0.188));
    c = mix(c, ground, max(grass * step(0.35, abs(p.x)), fill(p.y + 0.188)));
    c = brazier(c, p - vec2f(-0.345, -0.085), t, 1.0);
    c = brazier(c, p - vec2f(0.345, -0.085), t, 2.0);
    let front = blades(p, -0.505 + 0.05 * pow(abs(p.x) * 1.15, 2.0), 0.085, 42.0, t, 7.0);
    c = mix(c, vec3f(0.015, 0.02, 0.05), front);
    // Fireflies.
    for (var i = 0; i < 12; i++) {
        let k = f32(i);
        let at = vec2f(0.85 * sin(k * 2.4 + 0.21 * t * (0.4 + fract(k * 0.3))), -0.32 + 0.1 * sin(k * 5.0 + t * 0.37));
        c += vec3f(0.85, 1.0, 0.4) * exp(-length(p - at) * 190.0) * max(sin(t * 1.3 + k * 2.0), 0.0) * 1.2;
    }
    return vec4f(c, 1.0);
}
