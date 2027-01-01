#version 460
#include "common.glsl"

// Hands arrive already posed, from crates/render/src/hands.rs.

layout(location = 0) centroid out vec3 outPos;
layout(location = 1) centroid out vec3 outNormal;
layout(location = 2) out vec3 outRest;
layout(location = 3) out vec2 outWay;
layout(location = 4) centroid out float outOpen;
layout(location = 5) flat out uint outKind;
layout(location = 6) out vec3 outMark;

void main() {
    HandVertex v = F.hands.at[gl_VertexIndex];
    outPos = v.pos;
    outNormal = v.normal;
    outRest = v.rest;
    outWay = v.way;
    outOpen = v.open;
    outKind = v.kind;
    outMark = v.mark;
    gl_Position = F.viewProj * vec4(v.pos, 1.0);
}
