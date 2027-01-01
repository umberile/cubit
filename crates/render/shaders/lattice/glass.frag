#version 460
#include "common.glsl"
#include "lattice/crystal.glsl"

layout(set = 0, binding = 0) uniform sampler2D behindColor;
layout(set = 0, binding = 1) uniform sampler2D behindDepth;

// Where a position relative to the camera lands in the picture.
vec3 onScreen(vec3 pos) {
    vec4 c = F.viewProj * vec4(pos, 1.0);
    vec2 ndc = c.xy / max(c.w, 1e-3);
    return vec3(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, c.w);
}

// The opaque picture as seen along a ray that left the crystal at `from`. Colours bend by slightly
// different amounts.
vec3 through(vec3 from, vec3 dir, float reach, vec3 sky) {
    vec2 here = onScreen(inPos).xy;
    vec2 there = onScreen(from + dir * reach).xy - here;
    // The guess is poor for strong bends, and there is nothing to see past the picture's edges, so
    // it fades out towards both.
    vec2 room = smoothstep(vec2(0.0), vec2(0.14), 0.5 - abs(here - 0.5));
    there *= min(1.0, 0.16 / max(length(there), 1e-5)) * room.x * room.y;
    vec2 uv = clamp(here + there, 0.002, 0.998);
    vec3 c;
    c.r = textureLod(behindColor, clamp(here + there * 0.965, 0.002, 0.998), 0.0).r;
    c.g = textureLod(behindColor, uv, 0.0).g;
    c.b = textureLod(behindColor, clamp(here + there * 1.04, 0.002, 0.998), 0.0).b;
    return textureLod(behindDepth, uv, 0.0).r > 0.0 ? c : sky;
}

// Marches the reflected ray through the depth picture. What it misses comes from `sky`.
vec3 mirrored(vec3 pos, vec3 dir, vec3 sky) {
    const int STEPS = 24;
    float noise = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
    float last = 0.0, hit = -1.0, lo = 0.0;
    for (int i = 0; i < STEPS; i++) {
        float s = 1.5 * pow(1.42, float(i) + noise * 0.25);
        if (hit < 0.0) {
            vec3 at = onScreen(pos + dir * s);
            if (at.z > 0.1 && all(lessThan(abs(at.xy - 0.5), vec2(0.5)))) {
                float d = textureLod(behindDepth, at.xy, 0.0).r;
                float scene = d > 0.0 ? F.near / d : 1e9;
                if (scene < at.z && at.z - scene < (s - last) * 1.5 + 3.0) { hit = s; lo = last; }
            }
            last = s;
        }
    }
    if (hit > 0.0) {
        for (int i = 0; i < 5; i++) {
            float mid = 0.5 * (lo + hit);
            vec3 at = onScreen(pos + dir * mid);
            float d = textureLod(behindDepth, at.xy, 0.0).r;
            if (d > 0.0 && F.near / d < at.z) hit = mid; else lo = mid;
        }
        vec3 at = onScreen(pos + dir * hit);
        vec2 uv = at.xy;
        // If the ray only slipped behind something, it did not really meet it.
        float gap = at.z - F.near / max(textureLod(behindDepth, uv, 0.0).r, 1e-9);
        float met = 1.0 - smoothstep(0.5 + 0.02 * at.z, 1.5 + 0.04 * at.z, abs(gap));
        vec2 rim = smoothstep(vec2(0.5), vec2(0.42), abs(uv - 0.5));
        // The picture has no air in it yet, and distant things must not stay clear in the mirror.
        sky = mix(sky, textureLod(behindColor, uv, 0.0).rgb, rim.x * rim.y * met * exp(-hit / 3500.0));
    }
    return sky;
}

// The lines of light in the street: a triangular lattice at some depth, and the joints on top.
float latticeLines(vec2 p, float size, float width, float pixel) {
    float sum = 0.0;
    float w = max(width, pixel * 0.7);
    for (int i = 0; i < 3; i++) {
        float d = abs(fract(dot(p, HEX[i].yx) / size + 0.5) - 0.5) * size;
        sum = max(sum, (1.0 - smoothstep(w * 0.5, w * 1.5, d)) * (width / w));
    }
    return sum * (1.0 - smoothstep(0.1, 0.5, pixel / size));
}

void main() {
    uint shape = inTag & 0xffu;
    uint material = (inTag >> 8) & 0xffu;
    float seed = float(inTag >> 16) / 65535.0;
    vec3 N = normalize(inNormal);
    vec3 V = -normalize(inPos);
    float dist = length(inPos);
    float height = F.height + inPos.y;
    float along = F.inward - inPos.x;
    float power = powerHere(height, along, F.across + inPos.z);
    float pixel = max(length(dFdx(inLocal)), length(dFdy(inLocal)));
    float nv = sat(dot(N, V));
    vec3 gem = gemAt(along);
    vec3 vein = veinLight(gem, along);

    Turn turn = turnHere(N);
    vec3 into = refract(-V, N, AIR_TO_CRYSTAL);
    vec3 ray = toPiece(turn, into);
    vec3 reflected = reflect(-V, N);
    vec3 sky = hall(reflected, gem, height, along, 0.0);
    float shine = fresnelAt(nv, 0.045);
    vec3 color;

    if (material == STREET) {
        // Polished flat on both sides, so it bends nothing. It only swallows light.
        vec3 below = textureLod(behindColor, onScreen(inPos).xy, 0.0).rgb;
        color = below * (N.y > 0.5 ? 0.30 : 0.75);
        if (N.y > 0.5) {
            vec2 p = inLocal.xz;
            vec2 slip = ray.xz / max(abs(ray.y), 0.3);
            // Big triangular panes, no two of them cut from quite the same crystal.
            vec3 pane = floor(vec3(dot(p, HEX[0].yx), dot(p, HEX[1].yx), dot(p, HEX[2].yx)) / 46.25);
            float cut = hash31(pane + floor(along / 185.0));
            color = mix(color, vein * gem * (0.015 + 0.07 * cut * cut) * power, 0.15 + 0.5 * cut);
            float fine = latticeLines(p, 4.625, 0.02, pixel);
            float coarse = latticeLines(p + slip * 1.0, 46.25, 0.10, pixel);
            float deepLines = latticeLines(p + slip * 2.4, 46.25, 0.16, pixel);
            color += vein * (fine * 0.05 + coarse * 0.45 + deepLines * 0.22 * gem) * power;
            sky = mirrored(inPos, reflected, sky);
        }
        color = mix(color, sky, shine);
    } else {
        bool dead = material == JASPER;
        vec3 exitFacet, secondFacet;
        float size = inHalf.x;
        ray = normalize(ray + vec3(0.0, 0.02 * growthLines(inLocal.y, seed, pixel) * smoothstep(0.02, 0.2, pixel), 0.0));
        into = toWorld(turn, ray);
        float len = leaves(shape, inLocal, ray, exitFacet);
        vec3 away = inLocal + ray * len;
        vec3 outward = refract(ray, -exitFacet, 1.55);
        bool trapped = dot(outward, outward) < 0.1;
        vec3 bounced = reflect(ray, exitFacet);
        float more = leaves(shape, away - exitFacet * size * 0.01, bounced, secondFacet);

        vec3 tint = dead ? pow(vec3(0.60, 0.13, 0.09), vec3(0.3 + len / size * 0.55))
                         : pow(gem, vec3(len / size * (material == LIT ? 0.42 : 0.16)));
        // A ray caught by total reflection leaves through the facet after next.
        vec3 dir = toWorld(turn, trapped ? bounced : outward);
        vec3 from = inPos + into * len + (trapped ? dir * more : vec3(0.0));
        vec3 seen = through(from, dir, size * 3.0, hall(dir, gem, height, along, 0.3));
        color = seen * tint * (trapped ? 0.8 : 1.0);

        float lit = (dead ? 0.0 : material == LIT ? 1.0 : 0.35) * power;
        float core = nearVein(inLocal, ray, len, size * 0.32);
        float echo = nearVein(away, bounced, more, size * 0.12);
        color += vein * lit * (core * mix(gem, vec3(1.0), 0.25) * 0.42 + echo * 0.9 * tint);
        color += (dead ? vec3(1.0, 0.3, 0.2) * hall(vec3(0.0, 1.0, 0.0), gem, height, along, 1.0) : vein * (0.05 + 0.3 * lit)) * tint * veils(inLocal, ray, len, seed, pixel);
        color = mix(color, sky, shine);
        vec3 rim = hall(reflect(-V, normalize(N + V * 0.4)), gem, height, along, 0.5) * 2.5 + vein * lit * 0.25;
        color += rim * edgeLine(shape, pixel);
    }

    color += lampLight(V, dist) * 0.25 * pow(nv, 60.0);
    outColor = vec4(color, 0.5);
    outNormal = vec4(N * 0.5 + 0.5, 1.0);
}
