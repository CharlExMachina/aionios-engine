// A linear luminance ramp, its PQ-encoded value, and signed sentinels.
fn pq(nits: f32) -> f32 {
    let p = pow(nits / 10000., 2610. / 16384.);
    return pow((3424. / 4096. + (2413. / 128.)*p) / (1. + (2392. / 128.)*p), 2523. / 32.);
}
@fragment
fn fs(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let patches = array(0., 1., 10., 100., 203., 400., 1000., 4000., 10000.);
    let i = u32(pixel.x);
    var level = f32(i) * 10000. / 4096.;
    if pixel.y > 1. { level = patches[i % 9u]; }
    return vec4f(pq(level), level, -0.25, 1.);
}
