// Ribbons: folded sheets of light, each a thin bright edge over a long soft fall-off.

fn fold(x: f32, t: f32, k: f32) -> f32 {
    return sin(x * 1.3 + t * 0.7 + k * 1.9) * 0.16 + sin(x * 2.7 - t * 0.45 + k * 4.1) * 0.07 + sin(x * 0.6 + t * 0.23 + k) * 0.12;
}

fn piko_main(frag_coord: vec2f) -> vec4f {
    let res = piko.resolution;
    let uv = frag_coord / res;
    let x = uv.x * res.x / res.y;
    let t = piko.time * piko_props.speed * 0.35;
    var color = mix(vec3f(0.015, 0.02, 0.06), vec3f(0.05, 0.015, 0.08), uv.y);

    for (var i = 0; i < 7; i++) {
        let k = f32(i);
        let base = 0.36 + k * 0.055;
        let y = base + fold(x + k * 0.21, t, k * 0.35) * (0.8 + 0.2 * sin(t * 0.3 + k));
        let d = uv.y - y;
        // Above the edge the light stops at once; under it, it hangs like cloth.
        let edge = exp(-abs(d) * 260.0);
        let cloth = smoothstep(0.0, 0.004, d) * exp(-d * 7.5);
        let pleat = 0.55 + 0.45 * sin(x * 9.0 + k * 2.3 + t * 1.4 + d * 14.0);
        let hue = 0.53 - k * 0.055 - x * 0.04 + 0.05 * sin(t * 0.2);
        let tint = 0.5 + 0.5 * cos(6.28318 * (vec3f(hue) + vec3f(0.0, 0.33, 0.67)));
        color += tint * (edge * 0.9 + cloth * pleat * 0.2);
    }
    let d = uv - 0.5;
    color *= 1.0 - dot(d, d) * 0.7;
    return vec4f(color / (1.0 + color * 0.4), 1.0);
}
