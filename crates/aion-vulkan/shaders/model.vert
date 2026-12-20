#version 450
layout(location = 0) in vec3 position;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec2 coord;
layout(location = 3) in vec4 tint;
#ifdef SKINNED
layout(location = 4) in uvec4 joints;
layout(location = 5) in vec4 weights;
layout(set = 1, binding = 0) uniform Pose {
    mat4 bone[256];
};
#endif
layout(push_constant) uniform Placement {
    mat4 model;
    vec4 camera;
};
layout(location = 0) out vec2 uv;
layout(location = 1) out vec3 color;
layout(location = 2) out vec3 direction;
void main() {
    mat4 skin = mat4(1.0);
#ifdef SKINNED
    skin = bone[joints.x] * weights.x + bone[joints.y] * weights.y
         + bone[joints.z] * weights.z + bone[joints.w] * weights.w;
#endif
    vec3 world = (model * skin * vec4(position, 1.0)).xyz;
    gl_Position = vec4(2.0 * (world.xy - camera.xy) / camera.zw, 0.5 - 0.05 * world.z, 1.0);
    direction = normalize(transpose(inverse(mat3(model))) * mat3(skin) * normal);
    color = tint.rgb;
    uv = coord;
}
