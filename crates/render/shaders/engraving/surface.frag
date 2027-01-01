#version 460
#include "common.glsl"
#include "shadow.glsl"

layout(location = 0) centroid in vec3 inPos;
layout(location = 1) centroid in vec3 inNormal;
layout(location = 2) centroid in vec3 inLocal;
layout(location = 3) centroid in vec3 inLocalNormal;
layout(location = 4) flat in vec3 inHalf;
layout(location = 5) flat in uint inTag;

layout(location = 0) out vec4 outColor;
layout(location = 1) out vec4 outNormal;

void main() {
    vec3 N = normalize(inNormal);
    float light = max(dot(N, F.sun), 0.0) * sunlit(inPos, N);
    outColor = vec4(vec3(0.8) * (0.06 + light), 0.0);
    outNormal = vec4(N * 0.5 + 0.5, 1.0);
}
