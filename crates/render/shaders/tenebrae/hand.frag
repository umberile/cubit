#version 460
#include "common.glsl"
#include "shadow.glsl"
#include "tenebrae/light.glsl"
#include "seams.glsl"
#include "district.glsl"

// Your hands, in the same light as the stone. Warmer than it, which is how you know they are alive. A
// wound is black, and what an angel has closed is gold.

layout(location = 0) centroid in vec3 inPos;
layout(location = 1) centroid in vec3 inNormal;
layout(location = 2) in vec3 inRest;      // place on the hand at rest, in metres
layout(location = 3) in vec2 inWay;
layout(location = 4) centroid in float inOpen;
layout(location = 5) flat in uint inKind;
layout(location = 6) in vec3 inMark;      // see HandVertex in crates/render/src/hands.rs

layout(location = 0) out vec4 outColor;   // as in surface.frag
layout(location = 1) out vec4 outNormal;

void main() {
    bool cloth = (inKind & 1u) != 0u;
    vec3 N = normalize(inNormal), V = -normalize(inPos);
    float pixel = max(length(dFdx(inRest)), length(dFdy(inRest)));
    float lit = litAt(F.inward), inside = smoothstep(2.0, 120.0, F.inward);
    float powered = min(powerAt(F.height), lit);

    vec3 albedo = cloth ? vec3(0.085, 0.080, 0.078) : vec3(0.50, 0.375, 0.295);
    float blotch = fbm(inRest * 90.0, pixel * 90.0);
    if (cloth) {
        // Coarse weave, across and along.
        vec2 thread = inWay / 0.0011;
        float weave = 0.5 + 0.5 * sin(thread.x * 6.2832) * sin(thread.y * 6.2832);
        albedo *= 0.8 + 0.5 * mix(weave, 0.5, smoothstep(0.15, 0.5, pixel / 0.0011));
    } else {
        albedo *= mix(vec3(0.90, 0.80, 0.78), vec3(1.08, 1.08, 1.06), blotch);
        albedo *= 0.94 + 0.12 * fbm(inRest * 1400.0, pixel * 1400.0);
    }
    float shine = cloth ? 0.0 : 0.05;

    // ---- Nails and the creases over the joints ----
    if (!cloth) {
        vec2 n = abs(inMark.xy);
        float rim = pow(pow(n.x, 3.5) + pow(n.y, 3.5), 1.0 / 3.5);
        float nail = smoothstep(1.06, 0.94, rim);
        albedo = mix(albedo, vec3(0.62, 0.48, 0.41), nail * 0.7);
        shine += 0.10 * nail;
        albedo *= 1.0 - 0.45 * (1.0 - smoothstep(0.0, 1.0, abs(rim - 1.0) / max(fwidth(rim), 1e-4) - 0.35)) * (inMark.y > 0.0 ? 1.0 : 0.6);
        float wave = 0.0007 * (noise3(inRest * 420.0) - 0.5) * 2.0;
        for (int i = -1; i <= 1; i++) {
            float away = abs(inMark.z + wave - float(i) * 0.0019);
            albedo *= 1.0 - (i == 0 ? 0.38 : 0.22) * (1.0 - smoothstep(0.0, 0.0007 + pixel, away));
        }
    }

    // ---- Seams ----
    Mend m = mendAt(inKind >> 1, inRest, pixel);
    albedo = mix(albedo, albedo * vec3(1.05, 0.72, 0.66), m.bare * 0.6);
    albedo = mix(albedo, vec3(0.012, 0.007, 0.006), m.black);

    // ---- Light ----
    float ndl = dot(N, F.sun);
    float sun = smoothstep(0.0, 0.15, ndl) * sunlit(inPos / HAND_SCALE, N) * inside * lit;
    // Light goes a little way into skin, and comes out red.
    vec3 wrap = cloth ? vec3(max(ndl, 0.0)) : mix(vec3(max(ndl, 0.0)), vec3(sat(ndl * 0.75 + 0.25)) * vec3(1.15, 0.95, 0.88), 0.5);
    float folds = mix(0.25, 1.0, smoothstep(0.1, 1.0, inOpen));
    vec3 light = SUN_COLOR * wrap * sun * 0.75 + fillOn(N, powerAt(F.height), inside, F.height, lit) * 0.50 * folds;
    // The lamp hangs below them, and comes back from whatever it falls on.
    light += F.lamp * LAMP * 0.15 * (0.25 + 0.75 * sat(dot(N, normalize(V - 0.55 * F.up - 0.45 * F.right)))) * folds;
    light += glowsOn(inPos / HAND_SCALE, N) * 0.38 * folds;
    vec3 color = albedo * light;
    vec3 halfway = normalize(V + F.sun + vec3(0.0, 1e-4, 0.0));
    color += shine * SUN_COLOR * sun * pow(sat(dot(N, halfway)), 26.0);
    color += shine * HEART * 0.5 * pow(1.0 - sat(dot(N, V)), 3.0) * powered * inside;
    if (m.gold > 0.0) {
        // A bead: it turns away at both sides, and its leading edge is still bright.
        vec3 leaf = GOLD * (0.42 + 0.8 * dot(light, vec3(0.33))) * (1.15 - 0.55 * m.side * m.side) + GOLD * 1.6 * m.fresh;
        color = mix(color, leaf, m.gold);
    }
    outColor = vec4(color, 0.0);
    outNormal = vec4(N * 0.5 + 0.5, 1.0);
}
