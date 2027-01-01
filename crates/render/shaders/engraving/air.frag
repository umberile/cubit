#version 460
#include "common.glsl"
#include "shadow.glsl"
#include "tone.glsl"
#include "engraving/lines.glsl"

layout(set = 0, binding = 0) uniform sampler2D colorTex;
layout(set = 0, binding = 1) uniform sampler2D depthTex;
layout(set = 0, binding = 2) uniform sampler2D aoTex;
layout(set = 0, binding = 4) uniform sampler2D normalTex;
layout(location = 0) in vec2 inUv;
layout(location = 0) out vec4 outColor;

const vec3 PAPER = vec3(0.850, 0.765, 0.605);
const vec3 INK = vec3(0.014, 0.011, 0.010);
const vec3 RED = vec3(0.40, 0.035, 0.018);

float depthAt(ivec2 at) {
    return texelFetch(depthTex, clamp(at, ivec2(0), textureSize(depthTex, 0) - 1), 0).r;
}

vec3 normalAt(ivec2 at) {
    return texelFetch(normalTex, clamp(at, ivec2(0), textureSize(normalTex, 0) - 1), 0).xyz * 2.0 - 1.0;
}

float occlusionAt(ivec2 at, float depth) {
    // Averages exactly one period of the noise, without crossing edges.
    ivec2 limit = textureSize(aoTex, 0) - 1;
    float sum = 0.0, weight = 0.0;
    for (int y = -2; y < 2; y++) {
        for (int x = -2; x < 2; x++) {
            ivec2 q = clamp(at + ivec2(x, y), ivec2(0), limit);
            float d = texelFetch(depthTex, q, 0).r;
            float w = max(1e-3, 1.0 - 14.0 * abs(d - depth) / max(depth, 1e-9));
            sum += texelFetch(aoTex, q, 0).r * w;
            weight += w;
        }
    }
    return sum / weight;
}

// Share of the first stretch of air that the sun reaches: beams between the piers. Not jittered,
// because noise in the light would fray the lines.
float beams(vec3 dir, float dist) {
    const int STEPS = 20;
    float reach = min(dist, 3600.0);
    float sum = 0.0, last = 0.0;
    for (int i = 0; i < STEPS; i++) {
        float s = (float(i) + 1.0) / float(STEPS);
        float next = reach * s * s;
        float t = mix(last, next, 0.5);
        sum += sunlitAir(dir * t) * insideAt(F.inward - dir.x * t) * (next - last);
        last = next;
    }
    return sum / 3600.0;
}

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 surface = texelFetch(colorTex, at, 0);
    float depth = depthAt(at);
    vec2 s = inUv * 2.0 - 1.0;
    vec3 ray = F.forward + F.right * s.x * F.tanX - F.up * s.y * F.tanY;
    vec3 dir = normalize(ray);
    float dist = depth > 0.0 ? F.near / depth * length(ray) : 1e9;
    float pixelAngle = 2.0 * F.tanY / F.size.y;

    // The heart of the city is bare paper, and lines stream out of it. Seen from outside, all its
    // light comes through the gate.
    bool outside = F.inward < 0.0;
    vec3 source = outside ? normalize(vec3(F.inward, 230.0 - F.height, -F.across)) : vec3(-1.0, 0.0, 0.0);
    vec3 side = normalize(vec3(-source.z, 0.0, source.x));
    float away = acos(clamp(dot(dir, source), -1.0, 1.0));
    float around = atan(dot(dir, cross(side, source)), dot(dir, side));
    float ray1 = hand2(vec2(around * 9.0, 1.0)).x + hand2(vec2(around * 31.0, 5.0)).x * 0.7;
    // From outside the wall already carries the glow, and more would drown the arch.
    float heart = outside ? exp(-away * 3.4) * (1.0 + ray1 * 1.1) : exp(-away * 2.8) * (1.0 + ray1 * 1.9);

    bool sky = depth <= 0.0;
    float end = F.height + dir.y * min(dist, 9000.0);
    float powered = powerAt(min(end, F.height * 0.35 + end * 0.65));
    float airLight = mix(mix(0.22, 0.74, smoothstep(-1400.0, -100.0, end)), 0.86 + 0.5 * heart, powered);
    // Nothing is out there: a ray that leaves through the gate, or starts outside, meets the void.
    bool gone = outside;
    if (!outside && dir.x > 1e-4) gone = F.height + dir.y * F.inward / dir.x < 560.0 && dist * dir.x > F.inward;

    float rays = cut(around / 6.2831853, away * 0.2, pixelAngle / max(sin(away), 1e-3) / 6.2831853, 1.0 / 8192.0);
    float veil = 0.0;   // how much of the picture here is air and not surface

    float light = surface.r, first = surface.g, second = surface.b;
    if (sky) {
        light = airLight;
        if (gone) {
            light = 0.03;
            float up = asin(clamp(dir.y, -1.0, 1.0));
            first = cut(up, atan(dir.z, dir.x), pixelAngle, 1.0 / 4096.0);
        } else {
            veil = 1.0;
        }
    } else {
        light *= mix(1.0, occlusionAt(at, depth), 0.85);
        float fade = gone ? 1.0 : exp(-pow(dist / mix(1100.0, 2400.0, powered), 1.5));
        light = mix(airLight, light, fade);
        veil = (1.0 - fade) * powered;
        light += heart * (1.0 - exp(-dist / 1500.0)) * 0.8 * powered;
    }
    // The heart burns out everything far away in front of it.
    float glare = smoothstep(0.50, 0.95, exp(-away * 3.4)) * smoothstep(900.0, 3500.0, dist);
    if (outside) {
        light += exp(-away * 4.0) * (0.42 + 0.9 * ray1);
        // Through the gate there is nothing but light.
        float beyond = dist + F.inward / max(-dir.x, 1e-3);
        glare = smoothstep(0.66, 0.92, exp(-away * 4.0));
        if (!sky && dir.x < 0.0) glare = max(glare, smoothstep(60.0, 700.0, beyond));
        light += glare;
    }
    if (!gone) light += beams(dir, dist) * 0.55;

    // ---- Contours ----
    // Depth is linear across a flat surface here, so a second difference finds only edges.
    int r = max(1, int(round(F.size.y / 1000.0)));
    float crease = 0.0, step = 0.0, before = depth, hidden = depth;
    vec3 n = normalAt(at);
    const ivec2 WAYS[4] = ivec2[](ivec2(1, 0), ivec2(0, 1), ivec2(1, 1), ivec2(1, -1));
    for (int i = 0; i < 4; i++) {
        float p = depthAt(at + WAYS[i] * r), q = depthAt(at - WAYS[i] * r);
        step = max(step, abs(p + q - 2.0 * depth) / max(max(max(p, q), depth), 1e-9));
        before = max(before, max(p, q));
        hidden = max(hidden, max(depthAt(at + WAYS[i] * r * 3), depthAt(at - WAYS[i] * r * 3)));
        // At a crease one side still agrees. Where neither does, the steps are finer than a pixel.
        float turnP = 1.0 - dot(normalAt(at + WAYS[i] * r), n), turnQ = 1.0 - dot(normalAt(at - WAYS[i] * r), n);
        crease = max(crease, turnP - turnQ * 3.0);
    }
    // An outline belongs to the nearer of the two things it parts, and thins with distance: first
    // only its outer half is left, then that goes too.
    float reach = F.near / max(before, 1e-9);
    float outer = before > depth * 1.02 ? 1.0 : smoothstep(700.0, 150.0, reach);
    float contour = smoothstep(0.015, 0.045, step * max(abs(dot(n, dir)), 0.1)) * outer;
    contour = max(contour, 0.8 * smoothstep(0.15, 0.5, crease) * smoothstep(1.1, 0.75, light) * smoothstep(3000.0, 300.0, reach));
    contour *= exp(-reach / 4200.0) * (1.0 - glare);
    if (outside) contour *= smoothstep(1.3, 0.9, light);
    // Where a near thing crosses a dark one, a sliver of paper keeps them apart.
    float halo = smoothstep(1.12, 1.5, hidden / max(depth, 1e-9)) * (1.0 - contour) * exp(-reach / 2500.0);

    // Engravers work in few tones: lights are left bare, and darks are closed up.
    light = clamp(light, 0.0, 1.0);
    light = mix(light, light * light * (3.0 - 2.0 * light), 0.7);
    float dark = 1.0 - light;
    dark *= 1.0 - 0.9 * halo;
    float one = inked(first, dark * (0.86 + 0.16 * dark));
    float two = inked(second, clamp((dark - 0.42) * 1.6, 0.0, 0.84));
    float three = inked(rays, 0.34 * veil * smoothstep(0.03, 0.30, away) * (1.0 + ray1 * 1.4) * (outside ? 0.0 : 1.0));
    float ink = 1.0 - (1.0 - one) * (1.0 - two) * (1.0 - three) * (1.0 - contour);

    // Paper: a little uneven, darker towards the edges of the sheet.
    float grain = hash21(gl_FragCoord.xy) - 0.5;
    float fibre = noise3(vec3(gl_FragCoord.xy * vec2(0.35, 0.11), 0.0)) - 0.5;
    vec3 paper = PAPER * (1.0 + 0.05 * fibre + 0.03 * grain) * (1.0 - 0.16 * pow(dot(s, s) * 0.5, 1.6));
    vec3 pigment = mix(INK, RED, sat(surface.a) * (sky ? 0.0 : 1.0) * (1.0 - contour));
    outColor = vec4(toScreen(mix(paper, pigment, ink * 0.985)), 1.0);
}
