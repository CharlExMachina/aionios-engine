#version 450
layout(location = 0) in vec3 vWorld;
layout(location = 1) in vec3 vNormal;
layout(location = 2) in vec4 vColor;
layout(location = 3) in float vDepth;
layout(location = 4) flat in float vGrid;
layout(push_constant) uniform Pass {
    mat4 proj;
    vec4 params;
} pc;
layout(location = 0) out vec4 outColor;
layout(constant_id = 0) const float sunX = 1.0;
layout(constant_id = 1) const float sunY = 1.0;
layout(constant_id = 2) const float sunZ = 1.0;
layout(constant_id = 3) const float sunR = 1.0;
layout(constant_id = 4) const float sunG = 1.0;
layout(constant_id = 5) const float sunB = 1.0;
layout(constant_id = 6) const float sunStrength = 1.0;
layout(constant_id = 7) const float groundR = 1.0;
layout(constant_id = 8) const float groundG = 1.0;
layout(constant_id = 9) const float groundB = 1.0;
layout(constant_id = 10) const float skyR = 1.0;
layout(constant_id = 11) const float skyG = 1.0;
layout(constant_id = 12) const float skyB = 1.0;
layout(constant_id = 13) const float ambientStrength = 1.0;
layout(constant_id = 14) const float fogR = 1.0;
layout(constant_id = 15) const float fogG = 1.0;
layout(constant_id = 16) const float fogB = 1.0;
layout(constant_id = 17) const float fogDensity = 1.0;
layout(constant_id = 18) const float fogStrength = 1.0;
float gridLines(vec2 uv, float width) {
    vec2 d = fwidth(uv) * width;
    vec2 g = smoothstep(vec2(0.0), d, abs(fract(uv - 0.5) - 0.5));
    return 1.0 - min(g.x, g.y);
}
void main() {
    vec3 base = vColor.rgb;
    float alpha = min(vColor.a, 1.0);
    if (pc.params.z < 0.5) {
        outColor = vec4(base, alpha);
        return;
    }
    vec3 n = normalize(vNormal);
    vec3 sun = normalize(vec3(sunX, sunY, sunZ));
    float diffuse = max(dot(n, sun), 0.0);
    float hemi = 0.5 + 0.5 * n.y;
    vec3 ambient = mix(vec3(groundR, groundG, groundB), vec3(skyR, skyG, skyB), hemi);
    vec3 color = base * (vec3(sunR, sunG, sunB) * diffuse * sunStrength + ambient * ambientStrength);
    if (vGrid > 0.5 && pc.params.w > 0.5) {
        vec3 an = abs(n);
        vec2 uv = an.y > 0.5 ? vWorld.xz : (an.x > 0.5 ? vWorld.zy : vWorld.xy);
        float fine = gridLines(uv, 1.2);
        float coarse = gridLines(uv * 0.25, 1.6);
        color *= 1.0 - 0.16 * fine - 0.22 * coarse;
    }
    if (pc.params.w > 0.5) {
        float fog = 1.0 - exp(-vDepth * fogDensity);
        color = mix(color, vec3(fogR, fogG, fogB), fog * fogStrength);
    }
    outColor = vec4(color, alpha);
}
