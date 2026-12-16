// Linear Rec.709, reference white = 1. The HDR gain and BT.2100
// conversion are independently tested against the f64 aion-color reference.
struct Picture {
    fault: atomic<u32>,
    words: array<u32>,
}
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> dst: Picture;
fn read_rgb(xy:vec2u) -> vec3f {
    let c = textureLoad(scene, xy, 0).rgb;
    // Catch nonfinite scene light before any clamping or quantization.
    if !all(abs(c) <= vec3f(65504.0)) {
        atomicStore(&dst.fault, 1u);
        return vec3f(0.);
    }
    return c;
}
fn codes(xy:vec2u) -> vec3f {
    let rgb = read_rgb(xy);
    let high = max(1., max(rgb.r,max(rgb.g,rgb.b)));
    let excess = high - 1.;
    let span = 1000. / 203. - 1.;
    let nits = rgb * (203. * (1. + span * excess / (span + excess)) / high);
    let wide = vec3f(
        dot(nits,vec3f(.627403896,.329283038,.043313066)),
        dot(nits,vec3f(.069097289,.919540395,.011362316)),
        dot(nits,vec3f(.016391439,.088013308,.895595253))
    );
    let p = pow(clamp(wide,vec3f(0.),vec3f(1000.)) * .0001, vec3f(2610./16384.));
    let pq = pow((3424./4096. + (2413./128.) * p) / (1. + (2392./128.) * p), vec3f(2523./32.));
    let y = dot(pq,vec3f(.2627,.6780,.0593));
    return vec3f(64. + 876. * y, 512. + (448./.9407) * (pq.b-y), 512. + (448./.7373) * (pq.r-y));
}
fn pack_two(pair:vec2f) -> u32 {
    let q = vec2u(round(pair));
    return (q.x << 6u) | (q.y << 22u);
}
// One invocation owns a 2x2 block and one interleaved CbCr pair. Average
// chroma in nonlinear code space before rounding. No padded scanlines.
@compute @workgroup_size(8,8) fn p010(@builtin(global_invocation_id) id:vec3u) {
    let size=textureDimensions(scene);
    let xy=id.xy*2u;
    if any(xy>=size) { return; }
    let a=codes(xy);
    let b=codes(xy+vec2u(1,0));
    let c=codes(xy+vec2u(0,1));
    let d=codes(xy+vec2u(1,1));
    let stride=size.x/2u;
    let at=stride*xy.y+id.x;
    dst.words[at]=pack_two(vec2f(a.x,b.x));
    dst.words[at+stride]=pack_two(vec2f(c.x,d.x));
    dst.words[stride*(size.y+id.y)+id.x]=pack_two((a.yz+b.yz+c.yz+d.yz)*.25);
}
@compute @workgroup_size(8,8) fn rgba(@builtin(global_invocation_id) id:vec3u) {
    let size=textureDimensions(scene);
    if any(id.xy>=size) {return;}
    let c=saturate(read_rgb(id.xy));
    let encoded=select(12.92*c,1.055*pow(c,vec3f(1./2.4))-.055,c>vec3f(.0031308));
    dst.words[size.x*id.y+id.x]=pack4x8unorm(vec4f(encoded,1.));
}
