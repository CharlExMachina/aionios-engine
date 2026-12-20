#include <metal_stdlib>
using namespace metal;

struct Sprite {
    float4 box;
    float4 source;
    float4 tint;
};

struct Point {
    packed_float3 position;
    packed_float3 normal;
    packed_float2 uv;
    uchar4 tint;
};

struct Weight {
    uchar4 joints;
    packed_float4 weights;
};

struct Placement {
    float4x4 model;
    float4 camera;
};

struct Painted {
    float4 position [[position]];
    float2 uv;
    float4 color;
};

struct Lit {
    float4 position [[position]];
    float2 uv;
    float3 color;
    float3 direction;
};

constant uint strip[6] = {0, 1, 2, 2, 1, 3};

static float3 linear_light(float3 c) {
    c = max(c, float3(0.));
    return mix(c / 12.92, pow((c + .055) / 1.055, float3(2.4)), step(float3(.04045), c));
}

vertex Painted sprite_vertex(uint vertex_index [[vertex_id]],
                             uint instance [[instance_id]],
                             device const Sprite* sprites [[buffer(0)]]) {
    Sprite s = sprites[instance];
    uint k = strip[vertex_index];
    float2 corner = float2(k & 1u, k >> 1u);
    Painted out;
    out.position = float4(s.box.xy + s.box.zw * corner, 0., 1.);
    out.uv = s.source.xy + s.source.zw * corner;
    out.color = s.tint;
    return out;
}

fragment float4 sprite_fragment(Painted in [[stage_in]],
                                texture2d<float> art [[texture(0)]],
                                sampler bilinear [[sampler(0)]]) {
    float4 c = art.sample(bilinear, in.uv) * in.color;
    return float4(linear_light(c.rgb), c.a);
}

static Lit place(Point p, float4x4 skin, constant Placement& placement) {
    float4x4 model = placement.model;
    float4 camera = placement.camera;
    float3 world = (model * skin * float4(float3(p.position), 1.)).xyz;
    float3 x = model[0].xyz;
    float3 y = model[1].xyz;
    float3 z = model[2].xyz;
    float3x3 normals = float3x3(cross(y, z), cross(z, x), cross(x, y)) * (1. / dot(x, cross(y, z)));
    float3x3 bend = float3x3(skin[0].xyz, skin[1].xyz, skin[2].xyz);
    Lit out;
    out.position = float4(2. * (world.xy - camera.xy) / camera.zw, .5 - .05 * world.z, 1.);
    out.direction = normalize(normals * bend * float3(p.normal));
    out.color = float3(p.tint.rgb) / 255.;
    out.uv = float2(p.uv);
    return out;
}

vertex Lit rigid_vertex(uint id [[vertex_id]],
                        device const Point* points [[buffer(0)]],
                        constant Placement& placement [[buffer(1)]]) {
    return place(points[id], float4x4(1.), placement);
}

vertex Lit skinned_vertex(uint id [[vertex_id]],
                          device const Point* points [[buffer(0)]],
                          constant Placement& placement [[buffer(1)]],
                          device const Weight* weights [[buffer(2)]],
                          constant float4x4* bone [[buffer(3)]]) {
    Weight w = weights[id];
    uint4 j = uint4(w.joints);
    float4 k = float4(w.weights);
    float4x4 skin = bone[j.x] * k.x + bone[j.y] * k.y + bone[j.z] * k.z + bone[j.w] * k.w;
    return place(points[id], skin, placement);
}

fragment float4 model_fragment(Lit in [[stage_in]],
                               texture2d<float> art [[texture(0)]],
                               sampler bilinear [[sampler(0)]]) {
    float3 base = art.sample(bilinear, in.uv).rgb * pow(in.color, float3(1. / 2.2));
    float3 n = normalize(in.direction);
    float3 key = normalize(float3(-.27, .85, .51));
    float sun = dot(key, n);
    float rim = pow(max(0., 1. - abs(n.z)), 2.6);
    float3 shade = mix(float3(.89, .84, .985), float3(1.075, 1.042, 1.01), smoothstep(-.48, .92, sun));
    float3 light = float3(.065, .045, .031) * smoothstep(.535, .58, sun);
    light += float3(.15, .115, .07) * rim * max(0., -n.x + n.y * .5);
    float3 lit = base * shade + light * smoothstep(.08, .42, max(base.r, base.g));
    return float4(linear_light(lit), 1.);
}
