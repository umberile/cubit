#version 460
#define REFINED
#include "common.glsl"
#include "shadow.glsl"
#include "engraving/lines.glsl"

// Your hands, cut by the same hand as the giants: lines go around the form, closer to black where it
// turns away. Skin is bare paper, a wound is black ink, and what an angel has closed is gold.

layout(location = 0) centroid in vec3 inPos;
layout(location = 1) centroid in vec3 inNormal;
layout(location = 2) in vec3 inRest;      // place on the hand at rest, in metres
layout(location = 3) in vec2 inWay;
layout(location = 4) centroid in float inOpen;
layout(location = 5) flat in uint inKind;
layout(location = 6) in vec3 inMark;      // see HandVertex in crates/render/src/hands.rs

layout(location = 0) out vec4 outColor;   // as in engraving/surface.glsl
layout(location = 1) out vec4 outNormal;

// The finest line spacing is a power of two of this, in metres.
const float UNIT = 0.0003;

struct Seam { float away; float along; vec3 across; };

// The nearest point of a seam.
Seam seamAt(uint index, vec3 p) {
    Seam s = Seam(1.0, 0.0, vec3(1.0, 0.0, 0.0));
    for (uint i = index * SEAM_POINTS; i < index * SEAM_POINTS + SEAM_POINTS - 1; i++) {
        vec4 a = F.seams[i], b = F.seams[i + 1];
        vec3 d = b.xyz - a.xyz;
        float t = sat(dot(p - a.xyz, d) / dot(d, d));
        vec3 off = p - a.xyz - d * t;
        float away = length(off);
        if (away < s.away) s = Seam(away, mix(a.w, b.w, t), off / max(away, 1e-6));
    }
    return s;
}

void main() {
    bool cloth = (inKind & 1u) != 0u;
    uint mark = inKind >> 1;
    vec3 N = normalize(inNormal);
    vec3 V = -normalize(inPos);
    float pixel = max(length(dFdx(inRest)), length(dFdy(inRest)));
    vec2 wayX = dFdx(inWay), wayY = dFdy(inWay);
    openLines(MONUMENT, 0.0);

    // ---- Light ----
    float powered = powerAt(F.height);
    float inside = insideAt(F.inward);
    float sun = smoothstep(0.02, 0.15, dot(N, F.sun)) * sunlit(inPos / HAND_SCALE, N) * inside;
    sun *= sat(0.30 + 1.1 * dot(N, F.sun));
    // The heart of the city is in the west. Everything else comes from above.
    float ambient = 0.06 + 0.40 * sat(0.5 - 0.5 * N.x) + 0.38 * sat(0.5 + 0.5 * N.y);
    ambient *= mix(0.55, 1.0, powered) * mix(0.7, 1.0, inside);
    float light = mix(ambient, 1.0, sun * 0.9);
    // The lamp is at your shoulder.
    light += F.lamp * 0.26 * sat(dot(N, normalize(V + 0.7 * F.up + 0.35 * F.right)));
    // A form darkens as it turns away, and in its folds.
    float turned = sat(dot(N, V));
    light *= mix(0.20, 1.0, smoothstep(0.0, 0.75, turned));
    light *= mix(0.12, 1.0, smoothstep(0.1, 1.0, inOpen));
    if (cloth) light *= 0.62;

    // ---- Lines ----
    const mat2 SLANT = mat2(0.74, 0.67, -0.67, 0.74);
    vec2 slanted = SLANT * inWay;
    float first = cut(inWay.x, inWay.y, length(vec2(wayX.x, wayY.x)), UNIT);
    float second = cut(slanted.y, slanted.x, length(vec2((SLANT * wayX).y, (SLANT * wayY).y)), UNIT);
    if (!cloth) second = mix(second, -1.0, smoothstep(0.26, 0.40, light));

    // ---- Nails and the creases over the joints ----
    float drawn = 0.0;
    if (!cloth) {
        vec2 n = abs(inMark.xy);
        float rim = pow(pow(n.x, 3.5) + pow(n.y, 3.5), 1.0 / 3.5);
        float nail = smoothstep(1.06, 0.94, rim);
        light = mix(light, max(light, 0.35 + 0.5 * light), nail);
        drawn = 1.0 - smoothstep(0.0, 1.0, abs(rim - 1.0) / max(fwidth(rim), 1e-4) - 0.35);
        // The tip of a nail stands over the finger, and its root only shows as a thin line.
        drawn *= inMark.y > 0.0 ? 1.0 : 0.6;
        float wave = 0.0007 * (noise3(inRest * 420.0) - 0.5) * 2.0;
        for (int i = -1; i <= 1; i++) {
            float away = abs(inMark.z + wave - float(i) * 0.0019) / pixel;
            drawn = max(drawn, (1.0 - smoothstep(0.3, 1.1, away)) * (i == 0 ? 0.9 : 0.6) * smoothstep(0.35, 0.55, noise3(inRest * 260.0 + float(i) * 9.0)));
        }
        light *= 1.0 - drawn;
        first = max(first, drawn);
    }

    // ---- Seams ----
    float gold = 0.0;
    if (mark > 0u) {
        vec2 state = F.seamState[mark - 1u];
        Seam s = seamAt(mark - 1u, inRest);
        float rough = noise3(inRest * 900.0) - 0.5;
        float ends = smoothstep(0.0, 0.10, s.along) * smoothstep(0.0, 0.10, state.x - s.along);
        float closed = state.x * state.y * 1.04;
        float mended = smoothstep(0.0, 0.03, closed - s.along);
        float here = step(s.along, state.x) * (0.35 + 0.65 * ends);
        // An open wound is ragged, and held by stitches. Gold has run into all of it and stands proud.
        float wide = here * mix(0.00115 + 0.0011 * rough, 0.00150 + 0.0004 * rough, mended);
        float wound = here > 0.0 ? 1.0 - smoothstep(-0.5, 0.5, (s.away - wide) / pixel) : 0.0;
        float stitch = abs(fract(s.along * 11.0) - 0.5) / 11.0 * 0.11;
        float thread = (1.0 - smoothstep(-0.5, 0.5, (stitch - 0.00032) / pixel)) * (1.0 - smoothstep(0.0034, 0.0042, s.away));
        wound = max(wound, thread * (1.0 - mended) * step(0.0, state.x - s.along) * step(0.05, s.along));
        gold = wound * mended;
        float black = wound * (1.0 - mended);
        // A little bare skin beside it keeps it apart from the shading.
        float margin = here * (1.0 - smoothstep(0.0028, 0.0052, s.away)) * (1.0 - wound);
        light = mix(light, max(light, 0.80), margin);
        light = mix(light, 0.0, black);
        first = mix(first, 1.0, black);
        light = mix(light, 0.95, gold);
        // The gold is a bead: it turns away at both sides, and its leading edge is still bright.
        float side = sat(s.away / max(wide, 1e-5));
        light -= 0.30 * gold * side * side;
        light += 0.4 * gold * smoothstep(0.10, 0.0, abs(closed - s.along)) * step(state.y, 0.995);
    }
    outColor = vec4(light, max(first, 0.0), max(second, 0.0), -gold);
    outNormal = vec4(N * 0.5 + 0.5, MONUMENT / 3.0);
}
