#version 460
#include "common.glsl"

// Ambient occlusion does more here than in most games: with no sun there are no cast shadows,
// so this is what makes surfaces sit against each other.

layout(set = 0, binding = 0) uniform sampler2D depthTex;
layout(set = 0, binding = 1) uniform sampler2D normalTex;
layout(location = 0) in vec2 inUv;
layout(location = 0) out float outAo;

vec3 positionAt(vec2 uv, float depth) {
    float z = F.near / max(depth, 1e-9);
    vec2 s = uv * 2.0 - 1.0;
    return z * (F.forward + F.right * s.x * F.tanX - F.up * s.y * F.tanY);
}

void main() {
    float depth = texelFetch(depthTex, ivec2(gl_FragCoord.xy), 0).r;
    if (depth <= 0.0) { outAo = 1.0; return; }
    vec3 P = positionAt(inUv, depth);
    vec3 N = normalize(texelFetch(normalTex, ivec2(gl_FragCoord.xy), 0).xyz * 2.0 - 1.0);
    float z = F.near / depth;

    // The radius grows with distance, so a bolt head and a buttress both get contact shading.
    float radius = clamp(z * 0.09, 0.7, 60.0);
    float screen = 0.5 * radius / (z * F.tanY);
    float turn = 6.2832 * fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));

    const int TAPS = 14;
    float sum = 0.0;
    for (int i = 0; i < TAPS; i++) {
        float r = (float(i) + 0.5) / float(TAPS);
        float angle = turn + float(i) * 2.39996;
        vec2 uv = inUv + vec2(cos(angle) * F.tanY / F.tanX, sin(angle)) * sqrt(r) * screen;
        float d = textureLod(depthTex, uv, 0.0).r;
        if (d <= 0.0) continue;
        vec3 v = positionAt(uv, d) - P;
        float vv = dot(v, v);
        float falloff = max(0.0, 1.0 - vv / (radius * radius * 1.6));
        sum += max(0.0, dot(v, N) / sqrt(vv + 1e-6) - 0.06 - z * 1.2e-5) * falloff;
    }
    outAo = pow(sat(1.0 - 1.9 * sum / float(TAPS)), 1.4);
}
