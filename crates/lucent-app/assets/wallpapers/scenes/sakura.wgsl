// Sakura: a gate in still water under a snow-capped mountain, petals on the wind. Flat tones, anime style.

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

fn screen_point(frag_coord: vec2f) -> vec2f {
    let res = piko.resolution;
    return vec2f(frag_coord.x - 0.5 * res.x, 0.5 * res.y - frag_coord.y) / res.y;
}

fn blossom(p: vec2f, t: f32) -> vec4f {
    // Branches from the upper left, each carrying clouds of blossom in three flat tones.
    var color = vec4f(0.0);
    let sway = 0.008 * sin(t * 0.8 + p.x * 3.0);
    let q = p - vec2f(-0.95, 0.46 + sway * smoothstep(-0.9, 0.0, p.x));
    let limb = min(seg(q, vec2f(-0.2, 0.1), vec2f(0.42, -0.1)) - 0.013 * (1.0 - clamp(q.x * 1.6, 0.0, 0.8)), min(seg(q, vec2f(0.2, -0.03), vec2f(0.62, 0.02)) - 0.006, seg(q, vec2f(0.3, -0.06), vec2f(0.5, -0.22)) - 0.005));
    color = vec4f(0.23, 0.12, 0.2, fill(limb));
    var d = 1.0;
    var lit = 1.0;
    for (var i = 0; i < 19; i++) {
        let k = f32(i);
        var c = vec2f(-0.12 + 0.055 * k, 0.08 - 0.013 * k) + vec2f(0.05 * sin(k * 2.7), 0.075 * cos(k * 3.9) - 0.05 * smoothstep(8.0, 12.0, k) * fract(k * 0.5) * 2.0);
        var size = 0.055 + 0.035 * fract(k * 0.618);
        // Small tufts at the ends of the twigs.
        if i == 15 { c = vec2f(0.612, 0.018); size = 0.03; }
        if i == 16 { c = vec2f(0.56, 0.034); size = 0.021; }
        if i == 17 { c = vec2f(0.492, -0.212); size = 0.031; }
        if i == 18 { c = vec2f(0.45, -0.155); size = 0.02; }
        let lump = 0.03 * (noise(q * 30.0 + k) - 0.5) + 0.018 * (noise(q * 75.0) - 0.5);
        d = min(d, length(q - c) - size - lump);
        lit = min(lit, length(q - c - vec2f(0.014, 0.022)) - size * 0.9 - lump);
    }
    var tone = vec3f(0.93, 0.5, 0.67);
    tone = mix(tone, vec3f(1.0, 0.71, 0.82), fill(lit + 0.004));
    tone = mix(tone, vec3f(1.0, 0.89, 0.93), fill(lit + 0.022 + 0.03 * (noise(q * 60.0 + 3.0) - 0.5)));
    // Single flowers, darker and lighter, so the mass reads as blossom.
    let g = q * 62.0;
    let f = length(fract(g) - 0.5 - 0.25 * vec2f(sin(hash(floor(g)) * 50.0), cos(hash(floor(g)) * 31.0)));
    tone = mix(tone, vec3f(0.86, 0.36, 0.56), smoothstep(0.13, 0.08, f) * step(0.66, hash(floor(g) + 2.0)) * 0.8);
    let a = fill(d);
    return vec4f(select(color.rgb, tone, a > 0.0), max(color.a, a));
}

fn gate(p: vec2f) -> vec4f {
    let q = p - vec2f(0.36, -0.12);
    var d = min(box(vec2f(abs(q.x) - 0.115 - 0.012 * (0.3 - q.y), q.y - 0.12), vec2f(0.0115, 0.16)), box(q - vec2f(0.0, 0.2), vec2f(0.155, 0.009)));
    d = min(d, box(q - vec2f(0.0, 0.232), vec2f(0.012, 0.026)));
    let curve = 0.05 * q.x * q.x / 0.05;
    let beam = box(q - vec2f(0.0, 0.266 + curve * 0.55), vec2f(0.19, 0.0125));
    let roof = box(q - vec2f(0.0, 0.288 + curve * 0.62), vec2f(0.205, 0.0085));
    var c = mix(vec3f(0.72, 0.15, 0.17), vec3f(0.93, 0.31, 0.24), smoothstep(-0.004, 0.004, fract((q.x + 0.5) * 1.0) - 0.5 + 0.0));
    c = mix(vec3f(0.62, 0.13, 0.2), vec3f(0.95, 0.33, 0.25), smoothstep(-0.01, 0.01, q.x - sign(q.x) * 0.118) * 0.9 + 0.1);
    var out = vec4f(c, fill(min(d, beam)));
    out = mix(out, vec4f(0.2, 0.12, 0.2, 1.0), fill(roof));
    return out;
}

fn land(p: vec2f, t: f32) -> vec3f {
    let up = clamp((p.y + 0.12) / 0.62, 0.0, 1.0);
    var c = mix(vec3f(1.0, 0.8, 0.68), vec3f(0.98, 0.66, 0.74), smoothstep(0.0, 0.35, up));
    c = mix(c, vec3f(0.5, 0.56, 0.87), smoothstep(0.3, 1.0, up));
    let sun = length(p - vec2f(0.08, 0.2));
    c = mix(c, vec3f(1.0, 0.95, 0.86), fill(sun - 0.115));
    c += vec3f(0.35, 0.2, 0.12) * exp(-max(sun - 0.115, 0.0) * 7.0);
    // Long flat clouds.
    for (var i = 0; i < 3; i++) {
        let k = f32(i);
        let y = 0.16 + 0.1 * k;
        let n = fbm(vec2f(p.x * 2.2 + k * 7.0 + t * 0.012 * (1.0 + k * 0.5), (p.y - y) * 13.0));
        let body = n - 0.34 - abs(p.y - y) * 5.5;
        c = mix(c, vec3f(1.0, 0.86, 0.88), clamp(body * 18.0, 0.0, 1.0) * 0.75);
    }
    // The mountain: two sides, a ragged snow line.
    let m = p - vec2f(-0.27, 0.0);
    let slope = 0.31 - pow(abs(m.x), 0.86) * 0.66 + 0.006 * noise(vec2f(m.x * 60.0, 1.0));
    let peak = min(slope, 0.272 + 0.008 * noise(vec2f(m.x * 70.0, 4.0)));
    let side = smoothstep(-0.01, 0.02, m.x + 0.05 * (noise(p * 22.0) - 0.5) - (0.3 - p.y) * 0.08);
    let rock = mix(vec3f(0.47, 0.46, 0.75), vec3f(0.36, 0.35, 0.66), side);
    let snow = mix(vec3f(1.0, 0.96, 0.97), vec3f(0.79, 0.8, 0.95), side);
    let line = 0.15 + 0.05 * abs(fract(m.x * 12.0 + 0.3 * noise(vec2f(m.x * 25.0, 2.0))) - 0.5) * 2.0 + 0.02 * noise(vec2f(m.x * 90.0, 7.0));
    var hill = mix(rock, snow, fill(line - p.y));
    hill = mix(hill, vec3f(0.96, 0.74, 0.8), smoothstep(0.14, -0.12, p.y) * 0.8);
    c = mix(c, hill, fill(p.y - peak));
    // Misty hills with rows of trees.
    for (var i = 0; i < 3; i++) {
        let k = f32(i);
        let h = -0.045 - 0.028 * k + 0.1 * ridge(p.x + 3.0 * k, 3.0 + k, 2.2) + 0.007 * abs(sin(p.x * (70.0 - 12.0 * k) + k) ) * noise(vec2f(p.x * 20.0, k));
        let tint = mix(vec3f(0.72, 0.6, 0.82), vec3f(0.36, 0.34, 0.6), k / 2.0);
        c = mix(c, mix(tint, vec3f(0.97, 0.76, 0.82), smoothstep(h - 0.09, h - 0.14, p.y - 0.06) * 0.0 + 0.25 * smoothstep(h, h - 0.07, p.y)), fill(p.y - h));
    }
    let g = gate(p);
    return mix(c, g.rgb, g.a);
}

fn petals(p: vec2f, t: f32) -> vec4f {
    var out = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
        let k = f32(i);
        let size = 5.0 + 3.6 * k;
        let g = (p + vec2f(-t * (0.085 - 0.012 * k), t * (0.06 - 0.008 * k))) * size + k * 3.7;
        let c = floor(g);
        let h = hash(c + k * 11.0);
        if h > 0.68 {
            let spin = t * (0.9 + h * 1.6) + h * 40.0;
            let q = turn(fract(g) - 0.5 - 0.2 * vec2f(sin(spin * 0.7), cos(h * 50.0)), spin);
            let flat = 0.45 + 0.55 * abs(cos(spin * 1.3));
            // A petal: two arcs meeting in a point, a notch at the other end.
            let y = abs(q.y) / flat;
            let r = max(length(vec2f(q.x, y + 0.075)) - 0.13, 0.03 - length(vec2f(q.x - 0.125, y)));
            let a = fill(r / size) * (0.97 - 0.1 * k);
            out = vec4f(mix(out.rgb, mix(vec3f(1.0, 0.83, 0.89), vec3f(0.97, 0.62, 0.75), step(flat, 0.72)), a / max(a + out.a * (1.0 - a), 0.001)), a + out.a * (1.0 - a));
        }
    }
    return out;
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let p = screen_point(frag_coord);
    let t = piko.time * piko_props.speed;
    let shore = -0.12;
    var c: vec3f;
    if p.y > shore {
        c = land(p, t);
    } else {
        // The lake: the scene upside down, broken into flat bands that slide.
        let deep = shore - p.y;
        let wave = sin(p.y * 260.0 / (0.6 + deep * 4.0) + t * 1.6) * 0.004 + (noise(vec2f(p.x * 7.0 + t * 0.2, p.y * 60.0 - t * 0.5)) - 0.5) * 0.03 * (0.3 + deep * 2.0);
        c = land(vec2f(p.x + wave, shore + deep * 0.92 + abs(wave) * 0.5), t);
        c = mix(c, vec3f(0.43, 0.46, 0.78), 0.2 + 0.35 * smoothstep(0.0, 0.38, deep));
        let glint = step(0.8, noise(vec2f(p.x * 9.0 + sin(t * 0.3), p.y * 110.0 - t * 0.7))) * smoothstep(0.3, 0.0, abs(p.x - 0.08));
        c += vec3f(1.0, 0.85, 0.75) * glint * 0.42;
        c = mix(c, vec3f(1.0, 0.92, 0.9), fill(abs(deep - 0.001) - 0.0011) * 0.6);
    }
    let b = blossom(p, t);
    c = mix(c, b.rgb, b.a);
    let f = petals(p, t);
    c = mix(c, f.rgb, f.a);
    return vec4f(c, 1.0);
}
