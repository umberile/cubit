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
        // The same paper the city is printed on.
        outColor.rgb *= 1.0 + 0.022 * (cloud(p * vec2(0.35, 0.11)) - 0.5) + 0.014 * (hash(p) - 0.5);
    } else if (q.kind == 3) {
        // Upright strokes, as an engraver shades: a darker tone is a wider line.
        float dark = mix(q.from.x, q.from.y, clamp((p.x - q.box.x) / (q.box.z - q.box.x), 0.0, 1.0));
        float along = (p.x - q.box.x + 0.16 * (p.y - q.box.y)) / q.gap;
        float middle = abs(fract(along) - 0.5) * q.gap;
        outColor.a *= clamp(dark * q.gap * 0.5 - middle + 0.5, 0.0, 1.0);
    }
}
