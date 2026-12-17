#include <metal_stdlib>
using namespace metal;

struct Params {
    uint mode;
    float span;
    uint overlay;
    uint pad;
};

vertex float4 vs(uint i [[vertex_id]]) {
    const float2 xy[3] = {float2(-1., -1.), float2(3., -1.), float2(-1., 3.)};
    return float4(xy[i], 0., 1.);
}

static float3 to_linear(float3 c) {
    return select(c / 12.92, pow((c + .055) / 1.055, float3(2.4)), c > float3(.04045));
}

static float3 to_srgb(float3 c) {
    return select(12.92 * c, 1.055 * pow(c, float3(1. / 2.4)) - .055, c > float3(.0031308));
}

fragment float4 fs(float4 pos [[position]],
                   texture2d<float, access::read> scene [[texture(0)]],
                   texture2d<float, access::read> hud [[texture(1)]],
                   constant Params& p [[buffer(0)]]) {
    uint2 xy = uint2(pos.xy);
    float3 c = scene.read(xy).rgb;
    bool3 finite = (as_type<uint3>(c) & 0x7f800000u) != 0x7f800000u;
    c = select(float3(0.), max(c, float3(0.)), finite);
    if (p.overlay != 0u) {
        float4 o = hud.read(xy);
        float3 rgb = o.rgb;
        if (p.overlay == 2u && o.a > 0.) {
            rgb = rgb / o.a;
        }
        c = mix(c, to_linear(rgb), o.a);
    }
    if (p.mode == 0u) {
        return float4(to_srgb(saturate(c)), 1.);
    }
    float high = max(1., max(c.r, max(c.g, c.b)));
    float e = high - 1.;
    float gain = (1. + p.span * e / (e + p.span)) / high;
    return float4(c * gain, 1.);
}
