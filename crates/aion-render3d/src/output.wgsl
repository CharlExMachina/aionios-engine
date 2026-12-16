// Paint-calibrated output with a soft shoulder above reference white.
// Accept a single, resolved linear-light image. Preserve alpha for inspection.
struct Output {
    mode: u32,
    paper: f32,
    peak: f32,
    padding: u32,
}
@group(0) @binding(0) var source_image: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: Output;

fn pq_encode(nits:vec3f) -> vec3f {
    let t = pow(clamp(nits,vec3f(0.),vec3f(params.peak)) / 10000.,vec3f(2610./16384.));
    return pow((3424./4096.+(2413./128.)*t)/(1.+(2392./128.)*t),vec3f(2523./32.));
}

@fragment fn fs(@builtin(position) pos:vec4f) -> @location(0) vec4f {
    let v = textureLoad(source_image,vec2i(pos.xy),0);
    if params.mode == 0u {
        let c = saturate(v.rgb);
        let result = select(12.92*c,1.055*pow(c,vec3f(1./2.4))-.055,c>vec3f(.0031308));
        return vec4f(result,v.a);
    }
    let high = max(1.,max(v.r,max(v.g,v.b)));
    let headroom = (params.peak-params.paper)/params.paper;
    let excess = high-1.;
    let gain = (1.+headroom*(excess/(excess+headroom)))/high;
    let nits = v.rgb*gain*params.paper;
    if params.mode == 2u {
        return vec4f(nits/80.,v.a);
    }
    let wide = vec3f(
        dot(nits,vec3f(.627403895935,.329283038378,.043313065687)),
        dot(nits,vec3f(.069097289358,.919540395075,.011362315567)),
        dot(nits,vec3f(.016391438875,.088013307877,.895595253248)));
    return vec4f(pq_encode(wide),v.a);
}
