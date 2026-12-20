#version 450
layout(location = 0) in vec4 box;
layout(location = 1) in vec4 source;
layout(location = 2) in vec4 tint;
layout(location = 0) out vec2 uv;
layout(location = 1) out vec4 color;
void main() {
    vec2 corner = vec2(gl_VertexIndex & 1, gl_VertexIndex >> 1);
    gl_Position = vec4(box.xy + box.zw * corner, 0.0, 1.0);
    uv = source.xy + source.zw * corner;
    color = tint;
}
