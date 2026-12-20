#version 450
layout(set = 0, binding = 0) uniform sampler2D art;
layout(location = 0) in vec2 uv;
#ifdef MODEL
layout(location = 1) in vec3 color;
layout(location = 2) in vec3 direction;
#else
layout(location = 1) in vec4 color;
#endif
layout(location = 0) out vec4 pixel;
vec3 aionLinear(vec3 c) {
    c = max(c, vec3(0.0));
    return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), c));
}
void main() {
#ifdef MODEL
    vec3 base = texture(art, uv).rgb * pow(color, vec3(1.0 / 2.2));
    vec3 n = normalize(direction);
    vec3 key = normalize(vec3(-0.27, 0.85, 0.51));
    float sun = dot(key, n);
    float rim = pow(max(0.0, 1.0 - abs(n.z)), 2.6);
    vec3 shade = mix(vec3(0.89, 0.84, 0.985), vec3(1.075, 1.042, 1.01), smoothstep(-0.48, 0.92, sun));
    vec3 light = vec3(0.065, 0.045, 0.031) * smoothstep(0.535, 0.58, sun);
    light += vec3(0.15, 0.115, 0.07) * rim * max(0.0, -n.x + n.y * 0.5);
    vec3 lit = base * shade + light * smoothstep(0.08, 0.42, max(base.r, base.g));
    pixel = vec4(aionLinear(lit), 1.0);
#else
    vec4 c = texture(art, uv) * color;
    pixel = vec4(aionLinear(c.rgb), c.a);
#endif
}
