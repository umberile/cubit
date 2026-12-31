#version 460
#include "common.glsl"

layout(set = 0, binding = 0) uniform sampler2D source;
layout(location = 0) in vec2 inUv;
layout(location = 0) out vec3 outColor;

vec3 tap(vec2 uv) {
    vec3 c = min(textureLod(source, uv, 0.0).rgb, vec3(40.0));
    // Only the first step: keep what is brighter than its surroundings should be, without fireflies.
    if (push.params.x > 0.0) {
        float l = max(c.r, max(c.g, c.b));
        c *= smoothstep(1.0, 2.6, l) / (1.0 + 0.15 * l);
    }
    return c;
}

void main() {
    vec2 t = 1.0 / vec2(textureSize(source, 0));
    outColor = tap(inUv) * 0.5
             + (tap(inUv + t * vec2(-1, -1)) + tap(inUv + t * vec2(1, -1))
              + tap(inUv + t * vec2(-1, 1)) + tap(inUv + t * vec2(1, 1))) * 0.125;
}
