// One-bounce diffuse radiance probe. The origin, materials and area light
// match the compact CPU reference, with a distinct integration sequence.
const WIDTH: f32 = WIDTH_PLACEHOLDER;
const SAMPLES: u32 = SAMPLES_PLACEHOLDER;
const OFFSET: u32 = OFFSET_PLACEHOLDER;
struct Box { lo: vec3f, hi: vec3f, paint: vec3f }
struct Hit { pos: vec3f, normal: vec3f, paint: vec3f, range: f32 }
const GREY = vec3f(.72,.73,.75);
const BLOCKS = array(
    Box(vec3f(-1.1,-.05,-1.),vec3f(1.1,0.,1.),GREY),
    Box(vec3f(-1.1,2.,-1.),vec3f(1.1,2.05,1.),GREY),
    Box(vec3f(-1.1,0.,-1.05),vec3f(1.1,2.,-1.),vec3f(.76,.73,.68)),
    Box(vec3f(-1.15,0.,-1.),vec3f(-1.1,2.,1.),vec3f(.79,.077,.045)),
    Box(vec3f(1.1,0.,-1.),vec3f(1.15,2.,1.),GREY),
    Box(vec3f(-.85,0.,-.64),vec3f(-.31,1.13,.035),vec3f(.71,.65,.53)),
    Box(vec3f(-.12,0.,-.04),vec3f(.46,.52,.56),GREY),
    Box(vec3f(.715,0.,-1.),vec3f(.76,2.,1.),vec3f(.04,.54,.42))
);
fn trace(origin: vec3f, dir: vec3f, distance: f32) -> Hit {
    // Keep parallel slabs well-defined even on mobile shader translators.
    let inv = select(vec3f(1.) / dir, vec3f(1e20), abs(dir) < vec3f(1e-10));
    var hit = Hit(vec3f(0.),vec3f(0.),vec3f(0.),distance);
    for (var i=0u; i<8u; i++) {
        let b = BLOCKS[i];
        let low = (b.lo-origin) * inv;
        let high = (b.hi-origin) * inv;
        let near = min(low,high);
        let far = max(low,high);
        let t = max(near.x,max(near.y,near.z));
        if t>0. && t<hit.range && t<=min(far.x,min(far.y,far.z)) {
            var n = vec3f(0.,0.,-sign(dir.z));
            if t==near.x { n = vec3f(-sign(dir.x),0.,0.); }
            else if t==near.y { n = vec3f(0.,-sign(dir.y),0.); }
            hit = Hit(origin+dir*t,n,b.paint,t);
        }
    }
    return hit;
}
fn hash32(input: u32) -> u32 {
    var h=(input ^ (input>>16u))*0x7feb352du;
    h=(h ^ (h>>15u))*0x846ca68bu;
    return h ^ (h>>16u);
}
fn u01(v: u32) -> f32 { return (f32(v>>8u)+.5) * (1./16777216.); }
fn shade(hit: Hit, uv: vec2f) -> vec3f {
    if hit.normal.y < -.5 { return vec3f(0.); }
    let pos = vec3f(-.20,1.998,.21)+vec3f((uv.x-.5)*.70,0.,(uv.y-.5)*.62);
    let originPoint = hit.pos+hit.normal*.0001;
    let line = pos-originPoint;
    let weight=dot(hit.normal,line)*line.y;
    if weight<=0. || trace(originPoint,line,1.).range<1. { return vec3f(0.); }
    let r2=dot(line,line);
    return hit.paint*vec3f(23.,21.,18.)*(weight*(.7*.62/3.14159265359)/(r2*r2));
}
@fragment
fn fs(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let screen=(pixel.xy/WIDTH*2.-1.)*vec2f(1.1,-1.1);
    let h=trace(vec3f(0.,1.,3.25),normalize(vec3f(screen,-2.25)),10.);
    if h.range>=10. || (h.normal.y<-.5 && abs(h.pos.x+.2)<.35 && abs(h.pos.z-.21)<.31) {
        return vec4f(0.,0.,0.,1.);
    }
    let basis=select(vec3f(0.,1.,0.),vec3f(1.,0.,0.),abs(h.normal.y)>.5);
    let tangent=cross(basis,h.normal);
    let bitangent=cross(h.normal,tangent);
    let k=hash32((u32(pixel.x)+u32(pixel.y)*u32(WIDTH)) ^ OFFSET);
    let shift=vec2f(u01(hash32(k)),u01(hash32(k ^ 0x9e3779b9u)));
    var gi=vec3f(0.);
    for(var i=0u; i<SAMPLES; i++) {
        let uv=fract(vec2f((f32(i)+.5)/f32(SAMPLES),u01(reverseBits(i)))+shift);
        let theta=uv.y*6.28318530718;
        let wi=h.normal*sqrt(1.-uv.x)+(tangent*cos(theta)+bitangent*sin(theta))*sqrt(uv.x);
        let secondary=trace(h.pos+h.normal*.0001,wi,10.);
        if secondary.range<10. {
            let sampleKey=k+i*2u;
            gi+=shade(secondary,vec2f(u01(hash32(sampleKey)),u01(hash32(sampleKey+1u))));
        }
    }
    return vec4f(h.paint*gi/f32(SAMPLES),1.);
}
