#version 460
#include "common.glsl"
#include "shadow.glsl"
#include "district.glsl"

// Sunlight in the air, for one pixel in four, because it is smooth and expensive. Each of the sixteen in a
// block looks at other places along its way, and `air.frag` puts them together. A pattern that stays on the screen while the city moves behind it
// is the one thing that must not be seen.

layout(set = 0, binding = 0) uniform sampler2D depthTex;
layout(set = 0, binding = 2) uniform sampler2D aoTex;     // these two are not used
layout(set = 0, binding = 3) uniform sampler2D colorTex;
layout(location = 0) in vec2 inUv;
layout(location = 0) out vec2 outShafts;

#include "tenebrae/thickness.glsl"
#include "monolith/march.glsl"
#include "monolith/bayer.glsl"

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec2 s = inUv * 2.0 - 1.0;
    vec3 ray = F.forward + F.right * s.x * F.tanX - F.up * s.y * F.tanY;
    float depth = texelFetch(depthTex, min(at * 2, textureSize(depthTex, 0) - 1), 0).r;
    outShafts = march(normalize(ray), F.near * length(ray) / max(depth, 1e-9), bayer(at));
}
