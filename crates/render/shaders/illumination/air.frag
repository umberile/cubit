#version 460
#define ILLUMINATED
#define LINES_ON_SCREEN 150.0
#include "common.glsl"
#include "shadow.glsl"
#include "tone.glsl"
#include "engraving/lines.glsl"
#include "engraving/page.glsl"

// Engraving makes every tone out of lines. Here soft wash does that, and lines are kept for what is
// dark, near and still: they say where to look, and leave the eye somewhere to rest.

const vec3 PAPER = vec3(0.890, 0.815, 0.670);
// What is left of the light under the thickest wash: cool above the street, so that gold and paper
// look warm beside it, and brown below.
const vec3 COOL = vec3(0.020, 0.027, 0.054);
const vec3 BROWN = vec3(0.015, 0.0085, 0.006);
const vec3 INK = vec3(0.016, 0.012, 0.011);
const vec3 RED = vec3(0.47, 0.050, 0.024);

// Gold leaf: brown in the dark, and nearly white where it catches the light.
vec3 goldLeaf(float light) {
    vec3 c = mix(vec3(0.085, 0.036, 0.010), vec3(0.80, 0.47, 0.105), smoothstep(0.0, 0.62, light));
    c = mix(c, vec3(1.0, 0.83, 0.44), smoothstep(0.55, 1.15, light));
    return c + vec3(1.0, 0.86, 0.55) * max(light - 1.15, 0.0) * 0.5;
}

// Diluted ink: a few flat tones that run into each other, as in an aquatint.
float washOf(float dark) {
    float steps = dark * 5.0;
    float whole = floor(steps);
    float flatTone = (whole + smoothstep(0.30, 0.70, steps - whole)) / 5.0;
    return mix(dark, flatTone, 0.55);
}

// A surface without its lines. `share` is the red or gold on it, as the surface shader wrote it.
vec3 painted(vec3 paper, float dark, float share, float powered) {
    // Each layer of wash takes away the same share of what is left.
    vec3 c = paper * pow(mix(BROWN, COOL, powered), vec3(washOf(dark)));
    vec3 red = mix(RED * 1.25, RED * 0.16, dark);
    return mix(c, red, sat(share));
}

// What a mirror at `from` shows in direction `dir`: light and share, as the surface shader wrote them.
// Looks only at what is on the screen, and falls back to the air.
vec4 mirrored(vec3 from, vec3 dir, float air) {
    const int STEPS = 20;
    vec4 found = vec4(min(air, 0.75), 0.0, 0.0, 0.0);
    float last = 0.0;
    bool done = false;
    for (int i = 0; i < STEPS && !done; i++) {
        float t = 1.5 * exp2(float(i) * 0.45);
        vec3 p = from + dir * t;
        float z = dot(p, F.forward);
        if (z < 0.2) break;
        vec2 uv = vec2(dot(p, F.right) / F.tanX, -dot(p, F.up) / F.tanY) / z * 0.5 + 0.5;
        if (any(greaterThan(abs(uv - 0.5), vec2(0.5)))) break;
        float there = F.near / max(textureLod(depthTex, uv, 0.0).r, 1e-9);
        if (there < z && z - there < (t - last) * 1.5 + 2.0) {
            // It was passed somewhere in the last step.
            float a = last, b = t;
            for (int k = 0; k < 5; k++) {
                float m = mix(a, b, 0.5);
                vec3 q = from + dir * m;
                float zq = max(dot(q, F.forward), 0.2);
                vec2 w = vec2(dot(q, F.right) / F.tanX, -dot(q, F.up) / F.tanY) / zq * 0.5 + 0.5;
                if (F.near / max(textureLod(depthTex, w, 0.0).r, 1e-9) < zq) { b = m; uv = w; } else a = m;
            }
            found = textureLod(colorTex, uv, 0.0);
            found.r = mix(found.r, air, smoothstep(300.0, 2500.0, there));
            done = true;
        }
        last = t;
    }
    return found;
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 surface = texelFetch(colorTex, at, 0);
    float depth = depthAt(at);
    vec2 s = inUv * 2.0 - 1.0;
    vec3 ray = F.forward + F.right * s.x * F.tanX - F.up * s.y * F.tanY;
    vec3 dir = normalize(ray);
    bool sky = depth <= 0.0;
    float dist = sky ? 1e9 : F.near / depth * length(ray);
    float pixelAngle = 2.0 * F.tanY / F.size.y;

    bool outside = F.inward < 0.0;
    Heart h = heartAt(dir, outside);
    // Inside, the glow is smooth: its rays are drawn separately, and only on the air.
    if (!outside) h.glow = exp(-h.away * 2.8);
    float end = F.height + dir.y * min(dist, 9000.0);
    float powered = powerAt(min(end, F.height * 0.35 + end * 0.65));
    float airLight = mix(mix(0.16, 0.66, smoothstep(-1400.0, -100.0, end)), 0.90 + 0.4 * h.glow, powered);
    // Nothing is out there: a ray that leaves through the gate, or starts outside, meets the void.
    bool gone = outside;
    if (!outside && dir.x > 1e-4) gone = F.height + dir.y * F.inward / dir.x < 560.0 && dist * dir.x > F.inward;

    // How fast the picture slides past here. Fine lines that move further than their own spacing
    // from one frame to the next can only flicker, so they dissolve into the wash until it slows.
    vec3 slide = F.velocity - dir * dot(F.velocity, dir);
    float speed = length(cross(F.turn, dir) + slide / dist);
    float still = 1.0 - smoothstep(0.10, 0.45, speed);

    float light = airLight, veil = 1.0;   // veil: how much of the picture here is air
    float gold = sky ? 0.0 : sat(-surface.a);
    float glow = texture(bloomTex, inUv).r;
    if (sky) {
        if (gone) { light = 0.0; veil = 0.0; }
    } else {
        light = min(surface.r, 1.5) * mix(1.0, occlusionAt(at, depth), 0.8);
        // The upper city is drawn on bare paper, and only its deepest recesses stay dark.
        if (!outside) light += powered * 0.30 * max(1.0 - light, 0.0) * smoothstep(0.08, 0.45, light);
        float fade = gone ? 1.0 : exp(-pow(dist / mix(1000.0, 1900.0, powered), 1.3));
        light = mix(airLight, light, fade);
        veil = 1.0 - fade;
        light += h.glow * (1.0 - exp(-dist / 1500.0)) * 0.7 * powered;
    }
    float glare = smoothstep(0.50, 0.95, exp(-h.away * 3.4)) * smoothstep(900.0, 3500.0, dist);
    if (outside) {
        light += exp(-h.away * 4.0) * (0.42 + 0.5 * h.ray);
        float beyond = dist + F.inward / max(-dir.x, 1e-3);
        glare = smoothstep(0.66, 0.92, exp(-h.away * 4.0));
        if (!sky && dir.x < 0.0) glare = max(glare, smoothstep(60.0, 900.0, beyond));
        light += glare;
    }
    if (!gone) light += beams(dir, dist) * 0.45;

    Outline o = outlineAt(at, depth, dir, light);
    // Near things get a firm outline, and the far ones a pale one.
    float contour = o.contour * exp(-o.reach / 1500.0) * (1.0 - glare) * mix(1.0, 0.55, smoothstep(60.0, 700.0, o.reach));
    if (outside) contour *= smoothstep(1.3, 0.9, light);

    light = clamp(light, 0.0, 1.0);
    light = mix(light, light * light * (3.0 - 2.0 * light), 0.6);
    float dark = 1.0 - light;
    // Lines only where it is dark, sooner and blacker below the street than above it.
    float from = mix(0.36, 0.42, powered);
    float near = exp(-pow(dist / mix(700.0, 1100.0, powered), 2.0)) * (1.0 - 0.9 * gold);
    float one = sat((dark - from) / (0.95 - from)) * 0.66 * near;
    float two = sat((dark - from - 0.28) / (0.72 - from)) * 0.50 * near;
    float ink = 1.0 - (1.0 - inked(surface.g, one)) * (1.0 - inked(surface.b, two));
    // What the lines give up while the camera moves, the wash takes over, so the tone stays.
    ink = sky ? 0.0 : mix(1.0 - (1.0 - one) * (1.0 - two), ink, still);

    // Paper: a little uneven, darker towards the edges of the sheet.
    float grain = hash21(gl_FragCoord.xy) - 0.5;
    float fibre = noise3(vec3(gl_FragCoord.xy * vec2(0.35, 0.11), 0.0)) - 0.5;
    vec3 paper = PAPER * (1.0 + 0.04 * fibre + 0.02 * grain) * (1.0 - 0.14 * pow(dot(s, s) * 0.5, 1.6));

    // Where lines carry the dark, the wash under them is thinner, and paper shows between.
    vec3 color = painted(paper, dark * (1.0 - 0.30 * one), sky ? 0.0 : surface.a, outside ? 0.0 : (gone && sky ? 1.0 : powered));
    if (gold > 0.0) color = mix(color, mix(goldLeaf(surface.r), color, veil * 0.8), gold);
    color = mix(color, INK, ink * 0.90);
    // The street is polished, and holds a soft picture of what stands on it.
    float mirror = 0.0;
    if (!sky && !outside && abs(end) < 0.05 + dist * 2e-4 && abs(F.across + dir.z * dist) < 46.0 && dist < 900.0) {
        vec4 seen = mirrored(dir * dist, reflect(dir, vec3(0, 1, 0)), airLight);
        mirror = (0.08 + 0.42 * pow(1.0 - abs(dir.y), 5.0)) * smoothstep(900.0, 400.0, dist);
        vec3 image = painted(paper, 1.0 - clamp(seen.r, 0.0, 1.0), max(seen.a, 0.0), 1.0);
        color = mix(color, mix(image, goldLeaf(seen.r), sat(-seen.a)), mirror * (1.0 - 0.6 * gold));
    }
    // Rays from the heart are drawn in gold, and thin enough to forget.
    float rays = cut(h.around / 6.2831853, h.away * 0.2, pixelAngle / max(sin(h.away), 1e-3) / 6.2831853, 1.0 / 8192.0);
    rays = inked(rays, 0.20 * (1.0 + h.ray * 1.4)) * smoothstep(0.55, 1.0, veil) * powered * smoothstep(0.03, 0.30, h.away);
    if (!outside) color = mix(color, goldLeaf(0.55), rays * 0.55 * still);
    color = mix(color, INK, contour * mix(0.92, 0.60, gold));
    color += vec3(1.0, 0.78, 0.42) * glow * 0.16;
    outColor = vec4(toScreen(color), 1.0);
}
