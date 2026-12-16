// Final output transform. The scene is relative linear Rec.709 light where
// 1.0 is reference white. An optional sRGB-encoded overlay (overlay 1:
// straight alpha, 2: premultiplied) is composited in linear light. Mode 0 writes sRGB codes for an 8-bit
// drawable. Mode 1 writes extended linear sRGB for an EDR float drawable,
// with the aion-color shared-gain shoulder up to the negotiated headroom.
struct Params {
    mode: u32,
    span: f32,
    overlay: u32,
    pad: u32,
}
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var hud: texture_2d<f32>;
@group(0) @binding(2) var<uniform> p: Params;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let xy = array(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
    return vec4f(xy[i], 0., 1.);
}

fn to_linear(c: vec3f) -> vec3f {
    return select(c / 12.92, pow((c + .055) / 1.055, vec3f(2.4)), c > vec3f(.04045));
}
fn to_srgb(c: vec3f) -> vec3f {
    return select(12.92 * c, 1.055 * pow(c, vec3f(1. / 2.4)) - .055, c > vec3f(.0031308));
}

@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let xy = vec2i(pos.xy);
    var c = textureLoad(scene, xy, 0).rgb;
    // NaN and negative light never reach the display.
    c = select(vec3f(0.), max(c, vec3f(0.)), c == c);
    if p.overlay != 0u {
        let o = textureLoad(hud, xy, 0);
        var rgb = o.rgb;
        if p.overlay == 2u && o.a > 0. {
            rgb = rgb / o.a; // premultiplied overlay
        }
        c = mix(c, to_linear(rgb), o.a);
    }
    if p.mode == 0u {
        return vec4f(to_srgb(saturate(c)), 1.);
    }
    let high = max(1., max(c.r, max(c.g, c.b)));
    let e = high - 1.;
    let gain = (1. + p.span * e / (e + p.span)) / high;
    return vec4f(c * gain, 1.);
}
