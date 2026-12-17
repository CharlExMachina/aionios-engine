#include <metal_stdlib>
using namespace metal;

static float3 read_rgb(texture2d<float, access::read> scene, uint2 xy, device uint* dst) {
    float3 c = scene.read(xy).rgb;
    uint3 bits = as_type<uint3>(c) & 0x7f800000u;
    if (any(bits == uint3(0x7f800000u)) || any(abs(c) > float3(65504.))) {
        dst[0] = 1u;
        return float3(0.);
    }
    return c;
}

static float3 codes(texture2d<float, access::read> scene, uint2 xy, device uint* dst) {
    float3 rgb = read_rgb(scene, xy, dst);
    float high = max(1., max(rgb.r, max(rgb.g, rgb.b)));
    float excess = high - 1.;
    float span = 1000. / 203. - 1.;
    float3 nits = rgb * (203. * (1. + span * excess / (span + excess)) / high);
    float3 wide = float3(
        dot(nits, float3(.627403896, .329283038, .043313066)),
        dot(nits, float3(.069097289, .919540395, .011362316)),
        dot(nits, float3(.016391439, .088013308, .895595253)));
    float3 p = pow(clamp(wide, float3(0.), float3(1000.)) * .0001, float3(2610. / 16384.));
    float3 pq = pow((3424. / 4096. + (2413. / 128.) * p) / (1. + (2392. / 128.) * p), float3(2523. / 32.));
    float y = dot(pq, float3(.2627, .6780, .0593));
    return float3(64. + 876. * y, 512. + (448. / .9407) * (pq.b - y), 512. + (448. / .7373) * (pq.r - y));
}

static uint pack_two(float2 pair) {
    uint2 q = uint2(round(pair));
    return (q.x << 6u) | (q.y << 22u);
}

kernel void p010(texture2d<float, access::read> scene [[texture(0)]],
                 device uint* dst [[buffer(0)]],
                 uint2 id [[thread_position_in_grid]]) {
    uint2 size = uint2(scene.get_width(), scene.get_height());
    uint2 xy = id * 2u;
    if (any(xy >= size)) {
        return;
    }
    float3 a = codes(scene, xy, dst);
    float3 b = codes(scene, xy + uint2(1, 0), dst);
    float3 c = codes(scene, xy + uint2(0, 1), dst);
    float3 d = codes(scene, xy + uint2(1, 1), dst);
    device uint* words = dst + 1;
    uint stride = size.x / 2u;
    uint at = stride * xy.y + id.x;
    words[at] = pack_two(float2(a.x, b.x));
    words[at + stride] = pack_two(float2(c.x, d.x));
    words[stride * (size.y + id.y) + id.x] = pack_two((a.yz + b.yz + c.yz + d.yz) * .25);
}

kernel void rgba(texture2d<float, access::read> scene [[texture(0)]],
                 device uint* dst [[buffer(0)]],
                 uint2 id [[thread_position_in_grid]]) {
    uint2 size = uint2(scene.get_width(), scene.get_height());
    if (any(id >= size)) {
        return;
    }
    float3 c = saturate(read_rgb(scene, id, dst));
    float3 encoded = select(12.92 * c, 1.055 * pow(c, float3(1. / 2.4)) - .055, c > float3(.0031308));
    dst[1 + size.x * id.y + id.x] = pack_float_to_unorm4x8(float4(encoded, 1.));
}
