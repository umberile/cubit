#version 460
#include "common.glsl"

layout(set = 0, binding = 0) uniform sampler2D source;
layout(location = 0) in vec2 inUv;
layout(location = 0) out vec3 outColor;

vec3 tap(vec2 uv) {
    vec4 found = textureLod(source, uv, 0.0);
    // Refined Engraving keeps lines in its colours, and gold as a negative alpha. Only gold glows,
    // and hardly when it is faint.
    if (push.params.x > 1.5) return vec3(pow(clamp(-found.a, 0.0, 1.0), 3.0));
    vec3 c = min(found.rgb, vec3(40.0));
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
