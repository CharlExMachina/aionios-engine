#version 450
layout(set = 0, binding = 0) uniform sampler2D scene;
layout(location = 0) out vec4 pixel;
void main() {
    vec3 light = texelFetch(scene, ivec2(gl_FragCoord.xy), 0).rgb;
    pixel = vec4(mix(clamp(light, 0.0, 1.0), vec3(0.0), isnan(light)), 1.0);
}
