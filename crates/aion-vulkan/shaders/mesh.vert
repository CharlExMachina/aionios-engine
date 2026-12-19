#version 450
layout(location = 0) in vec3 inPos;
layout(location = 1) in vec3 inNormal;
layout(location = 2) in vec4 m0;
layout(location = 3) in vec4 m1;
layout(location = 4) in vec4 m2;
layout(location = 5) in vec4 m3;
layout(location = 6) in vec4 inColor;
layout(location = 7) in float inGrid;
layout(push_constant) uniform Pass {
    mat4 proj;
    vec4 params;
} pc;
layout(location = 0) out vec3 vWorld;
layout(location = 1) out vec3 vNormal;
layout(location = 2) out vec4 vColor;
layout(location = 3) out float vDepth;
layout(location = 4) flat out float vGrid;
void main() {
    mat4 model = mat4(m0, m1, m2, m3);
    vec4 world = model * vec4(inPos, 1.0);
    vWorld = world.xyz;
    vNormal = normalize(transpose(inverse(mat3(model))) * inNormal);
    vColor = inColor;
    vGrid = inGrid;
    vec4 clip = pc.proj * world;
    vDepth = clip.w;
    clip.z = pc.params.x * clip.w + pc.params.y * clip.z;
    gl_Position = clip;
}
