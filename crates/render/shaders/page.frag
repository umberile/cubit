#version 460
#include "page.glsl"
layout(location = 0) in flat int inQuad;
layout(location = 0) out vec4 outColor;

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float cloud(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f *= f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

void main() {
    Quad q = push.quads.at[inQuad];
    vec2 p = gl_FragCoord.xy;
    outColor = q.color;
    if (q.kind == 0) {
        ivec2 at = ivec2(p - q.box.xy) + ivec2(q.from);
        int i = at.y * SHEET + at.x;
        outColor.a *= float(push.sheet.at[i >> 2] >> ((i & 3) * 8) & 255u) / 255.0;
    } else if (q.kind == 2) {
        // Dark stone, a little lighter at the top, where the light is.
        vec2 inside = min(p - q.box.xy, q.box.zw - p) - q.gap;
        float edge = min(inside.x, inside.y);
        if (edge < 0.0) {
            float away = clamp(length(min(inside, vec2(0.0))) / max(q.gap, 1.0), 0.0, 1.0);
            outColor = vec4(vec3(0.0), 0.55 * (1.0 - away) * (1.0 - away));
        } else {
            float down = (p.y - q.box.y) / (q.box.w - q.box.y);
            outColor.rgb *= mix(1.45, 0.85, down) * (1.0 + 0.20 * (cloud(p * 0.012) - 0.5) + 0.12 * (cloud(p * vec2(0.09, 0.05)) - 0.5));
            // Too little to see, and enough that no steps show.
            outColor.rgb += (hash(p) - 0.5) / 160.0;
        }
    } else if (q.kind == 3) {
        outColor.a *= mix(q.from.x, q.from.y, clamp((p.x - q.box.x) / (q.box.z - q.box.x), 0.0, 1.0));
    }
}
