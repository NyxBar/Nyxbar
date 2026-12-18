// Night line: a lit train crosses the bay in front of a city, everything doubled in the water. Anime style.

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

fn tower_row(p: vec2f, base: f32, seed: f32, wide: f32, low: f32, high: f32) -> vec3f {
    // x: coverage, y: lit window, z: the building's own number
    let x = p.x / wide + seed * 7.0;
    let c = floor(x);
    let h = hash(vec2f(c, seed));
    let top = base + mix(low, high, h * h);
    let gap = 0.06 + 0.1 * hash(vec2f(c, seed + 3.0));
    let u = fract(x);
    var d = max(max((gap - u) * wide, (u - 1.0 + gap) * wide), p.y - top);
    // A step, an aerial.
    let step_w = 0.25 + 0.2 * h;
    d = min(d, max(abs(u - 0.5) * wide - step_w * wide * 0.6, p.y - top - 0.018 * step(0.4, h)));
    d = min(d, max(abs(u - 0.5) * wide - 0.0011, p.y - top - 0.05 * step(0.72, h)));
    let cells = vec2f(u * floor(5.0 + 4.0 * h), (p.y - base) * 78.0);
    let id = floor(cells);
    let f = fract(cells);
    let on = step(0.58, hash(id + vec2f(c * 13.0, seed * 5.0)));
    let w = on * step(0.2, f.x) * step(f.x, 0.8) * step(0.28, f.y) * step(f.y, 0.75) * step(gap + 0.05, u) * step(u, 0.95 - gap) * step(p.y, top - 0.008);
    return vec3f(fill(d), w, h);
}

fn city(p: vec2f, t: f32) -> vec3f {
    let base = -0.1;
    let up = clamp((p.y - base) / 0.6, 0.0, 1.0);
    var c = mix(vec3f(1.0, 0.45, 0.5), vec3f(0.5, 0.21, 0.55), smoothstep(0.0, 0.3, up));
    c = mix(c, vec3f(0.09, 0.09, 0.32), smoothstep(0.22, 0.85, up));
    c += vec3f(0.9, 0.95, 1.0) * (stars(p, 24.0, 0.6, t) + stars(p + 3.0, 45.0, 0.7, t) * 0.7) * smoothstep(0.15, 0.6, up);
    let m = length(p - vec2f(-0.38, 0.27));
    c += vec3f(0.5, 0.4, 0.55) * exp(-max(m - 0.085, 0.0) * 9.0) * 0.6;
    let sea = smoothstep(0.5, 0.56, fbm(p * 11.0 + 3.0));
    c = mix(c, mix(vec3f(1.0, 0.96, 0.86), vec3f(0.95, 0.85, 0.78), sea), fill(m - 0.085));
    for (var i = 0; i < 3; i++) {
        let k = f32(i);
        let y = 0.09 + 0.11 * k;
        let n = fbm(vec2f(p.x * 1.9 + k * 5.0 + t * 0.01 * (1.0 + k), (p.y - y) * 9.0)) - 0.38 - abs(p.y - y) * 4.0;
        c = mix(c, mix(vec3f(0.98, 0.52, 0.6), vec3f(0.38, 0.22, 0.54), clamp((y - p.y) * 18.0 + 0.5, 0.0, 1.0)), clamp(n * 22.0, 0.0, 1.0) * 0.8);
    }
    let a = tower_row(p, base, 1.0, 0.052, 0.05, 0.27);
    c = mix(c, mix(vec3f(0.36, 0.2, 0.5), vec3f(1.0, 0.75, 0.62), a.y * 0.55), a.x);
    let b = tower_row(p, base, 2.0, 0.078, 0.03, 0.24);
    let blink = step(0.3, fract(b.z * 9.0 + t * 0.02));
    c = mix(c, mix(vec3f(0.17, 0.12, 0.35), mix(vec3f(1.0, 0.82, 0.5), vec3f(0.55, 0.88, 1.0), step(0.7, b.z)), b.y * (0.55 + 0.45 * blink)), b.x);
    let d = tower_row(p, base, 5.0, 0.11, 0.012, 0.1);
    c = mix(c, mix(vec3f(0.085, 0.07, 0.22), vec3f(1.0, 0.75, 0.45), d.y), d.x);
    // Red lamps on the aerials.
    c += vec3f(1.0, 0.15, 0.2) * smoothstep(0.012, 0.0, length(p - vec2f(0.245, 0.155))) * (0.5 + 0.5 * sin(t * 2.0));
    return c;
}

fn bridge(c0: vec3f, p: vec2f, t: f32) -> vec3f {
    var c = c0;
    let deck = -0.135;
    let steel = vec3f(0.07, 0.06, 0.18);
    // The train.
    let long = 1.34;
    let run = piko.resolution.x / piko.resolution.y + long + 0.5;
    let front = fract(t * 0.045 + 0.62) * run - run * 0.5 + long * 0.5;
    let x = front - p.x;
    let y = p.y - deck - 0.0065;
    if x > -0.02 && x < long + 0.02 {
        let car = fract(x / 0.268);
        let nose = 0.055 * pow(clamp((y - 0.012) / 0.055, 0.0, 1.0), 2.0) * step(x, 0.12);
        var d = box(vec2f(x - long * 0.5 - nose, y - 0.034), vec2f(long * 0.5, 0.028)) - 0.005;
        d = max(d, 0.0028 - min(car, 1.0 - car) * 0.268);
        var body = mix(vec3f(0.86, 0.87, 0.95), vec3f(0.55, 0.55, 0.75), smoothstep(0.03, 0.005, y));
        body = mix(body, vec3f(0.16, 0.7, 0.72), step(abs(y - 0.018), 0.0035));
        let win = box(vec2f(abs(fract(x / 0.0447) - 0.5) * 0.0447, y - 0.041), vec2f(0.0155, 0.0115)) - 0.002;
        let warm = mix(vec3f(1.0, 0.9, 0.6), vec3f(1.0, 0.8, 0.48), noise(vec2f(floor(x / 0.0447), 3.0)));
        // Somebody in some of the windows.
        let seat = floor(x / 0.0447);
        let who = length(vec2f((fract(x / 0.0447) - 0.5) * 0.0447 - 0.004, y - 0.036)) - 0.006;
        let person = min(who, box(vec2f((fract(x / 0.0447) - 0.5) * 0.0447 - 0.004, y - 0.028), vec2f(0.009, 0.004)));
        body = mix(body, mix(warm, vec3f(0.35, 0.2, 0.3), fill(person) * step(0.5, hash(vec2f(seat, 8.0)))), fill(win));
        c = mix(c, body, fill(d));
    }
    c += vec3f(1.0, 0.85, 0.6) * (0.16 * exp(-abs(y - 0.035) * 26.0) * smoothstep(-0.05, 0.05, x) * smoothstep(long + 0.05, long - 0.05, x) + 0.5 * exp(-length(vec2f(x, y - 0.025)) * 42.0));
    c = mix(c, steel, fill(box(p - vec2f(0.0, deck - 0.006), vec2f(3.0, 0.0115))));
    // Masts, the wire, arches down to the water.
    let mast = abs(fract(p.x / 0.3 + 0.2) - 0.5) * 0.3;
    c = mix(c, steel, max(fill(box(vec2f(mast, p.y - deck - 0.065), vec2f(0.0016, 0.065))), fill(abs(p.y - deck - 0.108 - 0.012 * pow(mast / 0.15, 2.0)) - 0.0009)));
    let pier = abs(fract(p.x / 0.21) - 0.5) * 0.21;
    let arch = length(vec2f(pier, (p.y - deck + 0.075) * 1.3)) - 0.085;
    c = mix(c, steel, fill(max(-arch, box(p - vec2f(0.0, deck - 0.04), vec2f(3.0, 0.035)))));
    return c;
}

fn scene(p: vec2f, t: f32) -> vec3f {
    return bridge(city(p, t), p, t);
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let p = screen_point(frag_coord);
    let t = piko.time * piko_props.speed;
    let line = -0.205;
    var c: vec3f;
    if p.y > line {
        c = scene(p, t);
    } else {
        let deep = line - p.y;
        let shake = (noise(vec2f(p.x * 6.0, p.y * 95.0 - t * 1.1)) - 0.5) * (0.012 + deep * 0.11) + sin(p.y * 190.0 + t * 2.0) * 0.0018;
        c = scene(vec2f(p.x + shake, line + deep * 0.95), t) * vec3f(0.62, 0.6, 0.8) + vec3f(0.02, 0.01, 0.07);
        // A row of ripples catches the sky.
        let crest = smoothstep(0.7, 0.78, noise(vec2f(p.x * 5.0 + t * 0.15, p.y * 120.0 - t * 1.3)));
        c = mix(c, vec3f(0.95, 0.5, 0.62), crest * 0.22);
        c *= 1.0 - 0.45 * smoothstep(0.1, 0.32, deep);
    }
    return vec4f(c, 1.0);
}
