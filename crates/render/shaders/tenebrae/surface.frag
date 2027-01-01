#version 460
#include "common.glsl"
#include "shadow.glsl"
#include "tenebrae/light.glsl"
#include "monolith/sun.glsl"
#include "district.glsl"

// Bare stone in one light. Close by it has a grain, and from afar only its edges: nothing here is a
// pattern, because patterns are what tires the eye.

layout(location = 0) centroid in vec3 inPos;
layout(location = 1) centroid in vec3 inNormal;
layout(location = 2) centroid in vec3 inLocal;
layout(location = 3) centroid in vec3 inLocalNormal;
layout(location = 4) flat in vec3 inHalf;
layout(location = 5) flat in uint inTag;

// a: light bounced from nearby lit places. Noisy; the air pass smooths it.
layout(location = 0) out vec4 outColor;
layout(location = 1) out vec4 outNormal;

// Must match `Material` in crates/world/src/styles/engraving.rs, and the shapes there.
const uint FIGURE = 2, FEATHER = 3, STREET = 4, JASPER = 5, IRON = 6, TIMBER = 7, LIGHT = 8, EMBER = 9, VESSEL = 10;
const uint ARCH = 2, COLOSSUS = 4, WING = 5, ANGEL = 6, STAIR = 11;
// The mark of an arch with a line of gold along its inner edge.
const uint GILDED = 6;

// How far it is to the next border between two pieces, if a plain were broken into some of about size 1.
float broken(vec2 p) {
    vec2 cell = floor(p), f = p - cell, nearest = vec2(0.0);
    float least = 9.0;
    for (int i = 0; i < 9; i++) {
        vec2 o = vec2(i % 3 - 1, i / 3 - 1), q = cell + o;
        vec2 to = o + vec2(hash21(q), hash21(q + 57.0)) - f;
        float d = dot(to, to);
        if (d < least) { least = d; nearest = to; }
    }
    float border = 9.0;
    for (int i = 0; i < 9; i++) {
        vec2 o = vec2(i % 3 - 1, i / 3 - 1), q = cell + o;
        vec2 to = o + vec2(hash21(q), hash21(q + 57.0)) - f, apart = to - nearest;
        if (dot(apart, apart) > 1e-5) border = min(border, dot(0.5 * (to + nearest), normalize(apart)));
    }
    return border;
}

void main() {
    uint shape = inTag & 0xffu;
    uint material = (inTag >> 8) & 0xfu, mark = (inTag >> 12) & 0xfu;
    float seed = float(inTag >> 16) / 65535.0;
    vec3 N = normalize(inNormal);
    float dist = length(inPos);
    vec3 V = -inPos / max(dist, 1e-3);
    float height = F.height + inPos.y, inward = F.inward - inPos.x;
    // Metres inward, up and across, shared by all pieces so that joints run on from one to the next.
    vec3 W = F.phase + vec3(-inPos.x, inPos.y, inPos.z);
    vec3 a = abs(N);
    bool flatways = a.y > max(a.x, a.z);
    bool figure = material == FIGURE || material == FEATHER;
    bool stone = !figure && material != IRON && material != TIMBER && material != LIGHT && material != EMBER && material != VESSEL;
    bool even = max(abs(inLocalNormal.x), max(abs(inLocalNormal.y), abs(inLocalNormal.z))) > 0.999;
    vec2 uv = flatways ? W.xz : (a.x > a.z ? W.zy : W.xy);
    vec2 px = max(fwidth(uv), vec2(1e-5));
    float pixel = max(px.x, px.y);
    float near = max(length(dFdx(inLocal)), length(dFdy(inLocal)));
    float lit = litAt(inward), powered = min(powerAt(height), lit);
    vec4 district = districtAround(inward);
    float inside = smoothstep(2.0, 120.0, inward);

    // ---- What it is ----
    vec3 albedo = vec3(0.56, 0.55, 0.53);
    float wet = 0.0, gold = 0.0;
    vec3 glow = vec3(0.0);
    if (stone) {
        // Poured in lifts, 80 cubits by 40. They are faint, and they fade before they turn to noise.
        float tone = hash21(floor(uv / vec2(37.0, 18.5)) + a.zx * 31.0);
        float lines = even ? max(joint(uv.x, 37.0, 0.10, px.x), joint(uv.y, 18.5, 0.10, px.y)) : 0.0;
        albedo *= 1.0 + (tone - 0.5) * 0.05 * (1.0 - smoothstep(1.0, 4.0, pixel));
        albedo *= 0.92 + 0.16 * fbm(vec3(uv * vec2(0.021, 0.009), 1.0), pixel * 0.021);
        if (!flatways) albedo *= 0.90 + 0.20 * fbm(vec3(uv.x * 0.35, uv.y * 0.006, 2.0), px.x * 0.35);
        if (flatways && even) {
            // Slabs of 8 cubits: the smallest thing you can count from afar.
            lines = max(lines, 0.45 * max(joint(uv.x, 3.7, 0.018, px.x), joint(uv.y, 3.7, 0.018, px.y)));
            albedo *= 1.0 + 0.07 * (hash21(floor(uv / 3.7)) - 0.5) * (1.0 - smoothstep(0.3, 1.5, pixel));
        }
        if (near < 0.25) {
            // Trowelled smooth, with the sand showing where it has worn.
            vec3 at = inLocal + seed * 97.0;
            float close = 1.0 - smoothstep(0.05, 0.25, near);
            float wear = fbm(at * 1.1, near * 1.1), sand = fbm(at * 30.0, near * 30.0) - 0.5;
            albedo *= 1.0 + close * ((wear - 0.5) * 0.18 + sand * (0.15 + 0.5 * sat(wear * 2.4 - 0.9)));
        }
        albedo *= 1.0 - 0.45 * lines;
        // Under the street the same stone has gone dark and wet.
        float sunk = (1.0 - smoothstep(-130.0, -6.0, height)) * inside;
        // And so it does wherever a district falls apart.
        float spoilt = smoothstep(0.35, 1.0, district.y) * inside;
        sunk = max(sunk, spoilt * 0.85);
        float stain = sunk > 0.0 ? smoothstep(0.35, 0.65, fbm(vec3(uv.x * 0.05, uv.y * 0.006, 7.0), px.x * 0.05)) : 0.0;
        albedo *= mix(vec3(1.0), mix(vec3(0.42, 0.40, 0.39), vec3(0.19, 0.18, 0.175), stain), sunk);
        if (material == JASPER) albedo *= mix(vec3(1.0), vec3(1.15, 0.50, 0.42), sunk);
        wet = sunk * mix(0.25, 0.7, stain);
        if (district.y > 0.03 && near < 0.3) {
            // It cracks. While the city still pays, what it spends shows in the cracks.
            float side = flatways ? 0.0 : (a.x > a.z ? 7.3 : 13.9);
            vec2 at = uv + 0.35 * (vec2(noise3(W * 0.9), noise3(W * 0.9 + 40.0)) - 0.5);
            float part = smoothstep(0.0, 0.25, sqrt(district.y) * 1.05 - noise3(W * 0.05 + 11.0) * 0.8 - 0.15);
            float finer = smoothstep(0.35, 0.9, district.y) * smoothstep(0.35, 0.65, noise3(W * 0.16 + 23.0));
            float wide = 0.045 * (0.25 + district.y) * part * (0.35 + 1.3 * noise3(W * 1.7));
            float away = broken(at / 9.0 + side) * 9.0;
            float crack = part * (1.0 - smoothstep(wide * 0.5, wide * 0.5 + near, away)) * min(1.0, wide / near);
            away = broken(at / 2.3 + side * 1.7) * 2.3;
            crack = max(crack, part * finer * (1.0 - smoothstep(wide * 0.2, wide * 0.2 + near, away)) * min(1.0, 0.5 * wide / near));
            crack *= 1.0 - smoothstep(0.15, 0.3, near);
            albedo *= 1.0 - 0.9 * crack;
            glow += GLOW * 0.9 * crack * crack * district.w * smoothstep(0.15, 0.6, district.y) * (0.75 + 0.25 * sin(F.time * 1.3 + inward * 0.02));
        }
        if (material == STREET) {
            // A little darker than the walls: nobody should have to squint at the ground.
            albedo *= 0.60;
            wet = flatways ? 0.55 : 0.0;
        }
        if (shape == ARCH && mark == GILDED) {
            float r = length(vec2(inLocal.x, inLocal.y + inHalf.y)) / inHalf.x;
            gold = 1.0 - smoothstep(0.0, 1.0, (r - 0.872) * inHalf.x / max(near, 1e-3) + 0.5);
        }
    } else if (figure) {
        // Paler than the walls, and without a joint.
        albedo = vec3(0.70, 0.68, 0.645);
        albedo *= 0.97 + 0.06 * fbm(vec3(inLocal.xz, inLocal.y * 0.3) * (6.0 / inHalf.x) + seed * 31.0, near * 6.0 / inHalf.x);
        float sunk = (1.0 - smoothstep(-130.0, -6.0, height)) * inside;
        albedo *= mix(1.0, 0.45, max(sunk, 0.8 * smoothstep(0.35, 1.0, district.y) * inside));
    } else if (material == TIMBER) {
        float grain = fbm(vec3(inLocal.xz * 3.0, inLocal.y * 3.0) * (inHalf.y > max(inHalf.x, inHalf.z) ? vec3(1, 1, 0.05) : vec3(0.3, 0.3, 1)) + seed * 50.0, near * 3.0);
        albedo = vec3(0.150, 0.112, 0.082) * (0.75 + 0.5 * grain);
    } else if (material == IRON) {
        albedo = vec3(0.060, 0.058, 0.060);
        wet = 0.25;
    } else if (material == VESSEL) {
        // Smoother than anything else in the city, and darker.
        albedo = vec3(0.34, 0.335, 0.33) * (0.96 + 0.08 * fbm(vec3(inLocal.y * 0.012, inLocal.xz * 0.003), pixel * 0.012));
        wet = 0.35;
        // What is in it shows through one seam.
        // It grows thinner and redder as that is spent.
        float left = districtAt(inward + inLocal.x).z;
        float line = left == 0.0 ? 0.0 : 1.0 - smoothstep(0.0, 1.0, (abs(inLocal.y) - 0.0045 * inHalf.y * mix(0.3, 1.0, left)) / max(fwidth(inLocal.y), 1e-3));
        glow = mix(GLOW, vec3(1.0, 0.72, 0.36), smoothstep(0.0, 0.5, left)) * mix(0.9, 2.2, left) * line * min(1.0, 0.009 * inHalf.y / max(fwidth(inLocal.y), 1e-3));
        albedo *= 1.0 - 0.8 * (1.0 - smoothstep(0.0, 0.012 * inHalf.y, abs(inLocal.y)));
    } else if (material == LIGHT) {
        gold = 1.0;
    } else if (material == EMBER) {
        albedo = vec3(0.02);
        // A dead machine is black.
        glow = GLOW * 5.0 * lit;
    }

    // ---- Light ----
    float ndl = dot(N, F.sun);
    float facing = max(ndl, 0.0), sun = 0.0;
    if (facing > 0.0 && inside > 0.0) sun = (even ? sunOn(inPos, N, facing) : sunlit(inPos, N) * smoothstep(0.0, 0.12, ndl)) * inside * lit;
    // A wall that the light only grazes would be dark, and all walls are grazed here.
    float strength = mix(facing, 1.0, 0.22) * step(1e-4, facing);
    vec3 color = albedo * SUN_COLOR * strength * sun;
    vec3 fill = fillOn(N, powerAt(height), inside, height, lit);
    // The mains, along both walls of the underlayer.
    if (lit > 0.0 && height < 4.0 && inside > 0.0 && F.across + inPos.z < 500.0) {
        for (int i = 0; i < 2; i++) {
            vec2 to = vec2(-462.5 - height, (i == 0 ? -264.0 : 264.0) - (F.across + inPos.z));
            float r = length(to) + 0.5;
            fill += GLOW * (0.25 + sat(dot(N.yz, to / r))) * 20.0 / (r + 8.0) * exp(-r / 240.0) * inside * lit;
        }
    }
    color += albedo * fill * 0.34;
    vec3 mirror = reflect(-V, N);
    float fresnel = 0.05 + 0.75 * pow(1.0 - sat(dot(N, V)), 5.0);
    // What is polished holds a long reflection of the light at the end of the hall.
    color += wet * fresnel * HEART * 2.6 * pow(sat(-mirror.x), 24.0) * mix(0.15, 1.0, powered) * inside;
    color += wet * fresnel * SUN_COLOR * sun * pow(sat(dot(mirror, F.sun)), 50.0) * 2.0;
    float bounce = inside * (dot(albedo, vec3(0.33)) + wet * fresnel);
    bounce *= mix(0.05, 1.0, lit);
    if (inside > 0.0) bounce *= litAround(inPos, N, mirror, wet * 0.6);

    // Light leaves through the gate and rakes the wall around it.
    if (inside < 1.0) {
        vec3 gate = vec3(F.inward + 90.0, 250.0 - F.height, -F.across) - inPos;
        float d = length(gate);
        float raking = sat(dot(N, gate / max(d, 1.0)) * 1.4 + 0.10);
        color += (1.0 - inside) * albedo * (HEART * 2.4 * raking * exp(-d / 640.0) + SKY * 0.012 * (1.0 + N.y));
    }
    if (material == VESSEL && inward < 0.0) {
        // Outside, only its edge tells it from the dark.
        color = albedo * vec3(1.5, 1.42, 1.3) * pow(sat(dot(N, vec3(0.52, 0.80, 0.30))), 1.3);
    }
    // Eyes that are used to the dark make more of it.
    color += albedo * LAMP * mix(2.3, mix(3.0, 1.5, powerAt(height)), lit) * lampOn(inPos, N);

    if (gold > 0.0) {
        // Leaf: it takes its light from the same places, and gives a little more than it takes.
        vec3 leaf = GOLD * (0.34 + 0.50 * sun * strength + 0.35 * pow(sat(dot(N, V)), 3.0)) * mix(0.35, 1.0, powerAt(height)) * mix(0.14, 1.0, lit) * mix(0.5, 1.0, inside);
        color = mix(color, leaf, gold);
        bounce *= 1.0 - gold;
    }
    float dimmer = mix(1.0, 0.45, centreAt(inward));
    outColor = vec4(color * dimmer + glow, bounce * dimmer);
    outNormal = vec4(N * 0.5 + 0.5, 1.0);
}
