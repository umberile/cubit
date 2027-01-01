#version 460
#include "common.glsl"
#include "basilica/light.glsl"

layout(location = 0) centroid in vec3 inPos;
layout(location = 1) centroid in vec3 inNormal;
layout(location = 2) centroid in vec3 inLocal;
layout(location = 3) centroid in vec3 inLocalNormal;
layout(location = 4) flat in vec3 inHalf;
layout(location = 5) flat in uint inTag;

// a: how much of this light ambient occlusion must leave alone
layout(location = 0) out vec4 outColor;
layout(location = 1) out vec4 outNormal;

// Must match `Material` in crates/world/src/styles/basilica.rs.
const uint ALABASTER = 0, GOLD = 1, GLORY = 2, JASPER = 3, IRON = 4, CABLE = 5, EMBER = 6, GEM = 7,
           STREET_GLASS = 8, PEARL = 9;

// Anti-aliased joint lines. They fade out before they would turn into moire.
float joint(float x, float period, float width) {
    float w = fwidth(x);
    float d = abs(fract(x / period + 0.5) - 0.5) * period;
    return (1.0 - smoothstep(width - w * 0.5, width + w, d)) * (1.0 - smoothstep(0.08, 0.35, w / period))
           * min(1.0, width * 2.0 / max(w, 1e-5));
}

// What the street of glass reflects: the nave, guessed as two walls with piers and columns.
vec3 naveIn(vec3 dir, float across, float inward, vec3 beyond) {
    if (abs(dir.z) < 1e-4) return beyond;
    float side = sign(dir.z);
    float t = (277.0 * side - across) / dir.z;
    float up = t * dir.y, along = inward - t * dir.x;
    float blur = 2.0 + t * 0.02;
    float pier = abs(fract(along / 185.0 + 0.5) - 0.5) * 185.0;
    float ledge = abs(fract(up / 185.0 + 0.5) - 0.5) * 185.0;
    vec3 wall = lightFrom(vec3(0.0, 0.0, -side), 10.0, along, 1.0) * 0.8;
    wall *= mix(1.0, 0.62, smoothstep(50.0, 70.0, pier) * smoothstep(20.0, 60.0, ledge));
    wall *= mix(0.8, 1.0, smoothstep(9.0 - blur, 9.0 + blur, pier));
    float tc = (150.0 * side - across) / dir.z;
    if (tc > 0.0) {
        float column = abs(fract((inward - tc * dir.x - 462.5) / 740.0 + 0.5) - 0.5) * 740.0;
        wall *= mix(0.45, 1.0, smoothstep(17.0 - blur, 17.0 + blur, column));
    }
    return mix(beyond, wall, exp(-t / 2600.0) * insideAt(along));
}

void main() {
    uint material = (inTag >> 8) & 0xffu;
    float seed = float(inTag >> 16) / 65535.0;
    vec3 N = normalize(inNormal);
    vec3 V = -normalize(inPos);
    float dist = length(inPos);
    float height = F.height + inPos.y;
    float inward = F.inward - inPos.x;
    vec3 p = inLocal + seed * vec3(113.0, 57.0, 91.0);

    // Surface coordinates on the dominant face.
    vec3 a = abs(inLocalNormal);
    vec2 uv = a.x > a.y && a.x > a.z ? inLocal.zy : (a.y > a.z ? inLocal.xz : inLocal.xy);
    float pixel = max(length(dFdx(inLocal)), length(dFdy(inLocal)));

    vec3 albedo = vec3(0.8);
    vec3 f0 = vec3(0.04);
    float gloss = 0.5;
    vec3 glow = vec3(0.0);
    float bump = 0.0;

    if (material == ALABASTER) {
        // Panels of 40 and 8 cubits.
        vec2 panel = floor(uv / 18.5);
        float tone = hash21(panel + floor(seed * 91.0));
        float vein = pow(1.0 - abs(2.0 * fbm(p * 0.09 + fbm(p * 0.03, pixel * 0.03) * 3.0, pixel * 0.15) - 1.0), 9.0);
        albedo = mix(vec3(0.83, 0.81, 0.775), vec3(0.90, 0.885, 0.86), tone);
        albedo = mix(albedo, vec3(0.70, 0.60, 0.45), vein * 0.22);
        float lines = max(joint(uv.x, 18.5, 0.12), joint(uv.y, 18.5, 0.12));
        lines = max(lines, 0.55 * max(joint(uv.x, 3.7, 0.025), joint(uv.y, 3.7, 0.025)));
        albedo *= 1.0 - 0.55 * lines;
        gloss = 0.55 + 0.3 * tone;
    } else if (material == GOLD || material == STREET_GLASS) {
        float beaten = fbm(p * 0.7, pixel * 0.7);
        bump = 0.10 * beaten;
        f0 = mix(vec3(1.0, 0.70, 0.29), vec3(1.0, 0.78, 0.42), fbm(p * 0.05, pixel * 0.05));
        albedo = vec3(0.0);
        gloss = 0.8;
        if (material == STREET_GLASS) {
            // Clear at your feet, a mirror further off.
            float lines = max(joint(uv.x, 18.5, 0.10), joint(uv.y, 18.5, 0.10));
            float fres = pow(1.0 - sat(dot(N, V)), 4.0);
            float depth = fbm(vec3(uv * 0.06, 3.0) + V * 0.8, pixel * 0.06);
            glow = vec3(0.30, 0.17, 0.045) * (0.35 + depth) * (1.0 - fres) * powerAt(height);
            glow += vec3(1.0, 0.75, 0.35) * lines * 0.5 * powerAt(height);
            f0 *= mix(0.30, 1.0, fres);
            bump = 0.0;
            gloss = 0.95;
        }
    } else if (material == GLORY) {
        glow = vec3(3.4, 2.75, 1.8) * mix(0.75, 1.15, seed);
        albedo = vec3(0.0);
    } else if (material == JASPER) {
        float warp = fbm(p * 0.035, pixel * 0.035);
        float bands = fbm(vec3(p.x * 0.05, p.y * 0.22 + warp * 6.0, p.z * 0.05), pixel * 0.35);
        float dark = smoothstep(0.45, 0.62, fbm(p * 0.12 + 9.0, pixel * 0.3));
        albedo = mix(vec3(0.30, 0.035, 0.022), vec3(0.52, 0.13, 0.06), smoothstep(0.35, 0.7, bands));
        albedo = mix(albedo, vec3(0.055, 0.018, 0.02), dark * 0.75 * smoothstep(3.5, 0.5, pixel));
        // Damp has got in.
        float rot = smoothstep(0.52, 0.7, fbm(p * 0.05 + vec3(0, height * 0.004, 4.0), pixel * 0.12));
        albedo = mix(albedo, vec3(0.045, 0.04, 0.025), rot * 0.7);
        gloss = mix(0.85, 0.25, rot);
        bump = 0.25 * (1.0 - rot * 0.5) * fbm(p * 0.4, pixel * 0.4);
    } else if (material == IRON) {
        float rust = smoothstep(0.4, 0.68, fbm(p * 0.35, pixel * 0.35));
        albedo = mix(vec3(0.050, 0.050, 0.055), vec3(0.17, 0.060, 0.025), rust);
        f0 = mix(vec3(0.35), vec3(0.04), rust);
        gloss = mix(0.55, 0.1, rust);
        albedo *= 1.0 - 0.5 * joint(inLocal.y, 6.0, 0.06);
    } else if (material == CABLE) {
        albedo = vec3(0.022, 0.018, 0.018);
        gloss = 0.35;
    } else if (material == EMBER) {
        float beat = 0.72 + 0.28 * sin(F.time * (0.7 + seed) + seed * 40.0);
        if (seed > 0.7) beat *= step(0.25, hash21(vec2(floor(F.time * 9.0), seed * 100.0)));
        glow = vec3(6.0, 0.42, 0.10) * beat;
        albedo = vec3(0.05);
    } else if (material == GEM) {
        // Facets seen through facets, lit from inside.
        vec3 inside = refract(-V, N, 0.62);
        float core = fbm(p * 0.35 + inside * 3.5, pixel * 0.5);
        float cut = abs(fract(core * 5.0 + dot(inside, vec3(1.7, 2.3, 0.9))) - 0.5) * 2.0;
        float edge = pow(1.0 - sat(dot(N, V)), 3.0);
        glow = vec3(1.0, 0.055, 0.035) * (0.10 + 1.0 * pow(core, 3.0) + 0.35 * cut * core)
             + vec3(1.0, 0.35, 0.22) * edge * 0.7;
        albedo = vec3(0.06, 0.003, 0.003);
        f0 = vec3(0.10);
        gloss = 1.0;
    } else if (material == PEARL) {
        float nv = sat(dot(N, V));
        vec3 sheen = 0.5 + 0.5 * cos(6.2832 * (vec3(0.0, 0.33, 0.67) + nv * 1.3 + fbm(p * 0.012, pixel * 0.012) * 1.5));
        albedo = mix(vec3(0.86, 0.84, 0.83), sheen, 0.16);
        f0 = mix(vec3(0.08), sheen * 0.35, 0.6);
        gloss = 0.7;
    }

    if (bump > 0.0) {
        vec3 dx = dFdx(inPos), dy = dFdy(inPos);
        vec3 r1 = cross(dy, N), r2 = cross(N, dx);
        float det = dot(dx, r1);
        vec3 grad = sign(det) * (dFdx(bump) * r1 + dFdy(bump) * r2);
        // A triangle seen edge-on has no usable gradient, and dividing by it would give NaN.
        if (abs(det) > 1e-9) N = normalize(N - clamp(grad / abs(det), vec3(-0.5), vec3(0.5)));
    }

    float nv = sat(dot(N, V));
    vec3 fresnel = f0 + (max(vec3(gloss), f0) - f0) * pow(1.0 - nv, 5.0);
    vec3 color = albedo * lightFrom(N, height, inward, 1.0) * (1.0 - fresnel);
    vec3 bounce = reflect(-V, N);
    vec3 mirror = lightFrom(bounce, height, inward, 1.0 - gloss);
    if (material == STREET_GLASS && N.y > 0.9) mirror = naveIn(bounce, inPos.z + F.across, inward, mirror);
    color += mirror * fresnel * mix(0.35, 1.0, gloss);

    // Light spilling out through the gate onto the outside of the wall.
    float shade = 1.0 - insideAt(inward);
    if (shade > 0.0) {
        float d = length(vec3(min(inward, 0.0), height - 280.0, inPos.z + F.across) * vec3(1.0, 0.8, 0.8));
        color += shade * (albedo + f0 * 0.5) * vec3(1.0, 0.82, 0.55) * (0.9 * exp(-d / 210.0) + 0.05 * exp(-d / 1100.0));
    }

    // The lamp you carry.
    if (F.lamp > 0.0) {
        float cone = smoothstep(0.80, 0.97, dot(-V, F.forward));
        vec3 warm = vec3(1.0, 0.86, 0.66) * 190.0 * cone / (dist * dist + 9.0) * smoothstep(420.0, 60.0, dist);
        float spec = pow(nv, mix(12.0, 160.0, gloss * gloss)) * gloss;
        color += warm * (albedo * nv + fresnel * spec);
    }

    float share = max(glow.r, max(glow.g, glow.b));
    share = share / (share + max(color.r, max(color.g, color.b)) + 1e-4);
    outColor = vec4(color + glow, share);
    outNormal = vec4(normalize(inNormal) * 0.5 + 0.5, 1.0);
}
