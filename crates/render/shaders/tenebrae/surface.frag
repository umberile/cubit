#version 460
#include "common.glsl"
#include "shadow.glsl"
#include "tenebrae/light.glsl"
#include "monolith/sun.glsl"
#include "district.glsl"

// Cut stone in one light. Close by it has joints, a grain and worn edges, and from afar only its shape:
// all that is small fades before it could turn into a pattern, because patterns are what tires the eye.

layout(location = 0) centroid in vec3 inPos;
layout(location = 1) centroid in vec3 inNormal;
layout(location = 2) centroid in vec3 inLocal;
layout(location = 3) centroid in vec3 inLocalNormal;
layout(location = 4) flat in vec3 inHalf;
layout(location = 5) flat in uint inTag;
layout(location = 6) centroid in vec2 inWorn;

// a: light bounced from nearby lit places. Noisy; the air pass smooths it.
layout(location = 0) out vec4 outColor;
layout(location = 1) out vec4 outNormal;

// Must match `Material` in crates/world/src/styles/engraving.rs, and the shapes there.
const uint FIGURE = 2, FEATHER = 3, STREET = 4, JASPER = 5, IRON = 6, TIMBER = 7, LIGHT = 8, EMBER = 9, VESSEL = 10, FLAME = 11, CAP = 12,
           CLOTH = 13;
const uint BLOCK = 0, ARCH = 2, COLOSSUS = 4, WING = 5, ANGEL = 6, ROUND = 10, STAIR = 11, VEILED = 16, PLINTH = 18, CORNICE = 19,
           BALUSTER = 20, FLUTED = 21, JAMB = 22, RAIL = 23, DOOR = 24;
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

// How a joint between two stones is hollowed out: how deep it is at `x` from 0 to 1, and in `slope` how
// its sides lean. `wide` is half of it, in metres.
float groove(float x, float period, float wide, float pixel, out float slope) {
    float d = (fract(x / period + 0.5) - 0.5) * period, w = wide + pixel;
    float in_ = 1.0 - smoothstep(0.0, w, abs(d));
    float keep = min(1.0, wide / w) * (1.0 - smoothstep(0.06, 0.22, pixel / period));
    // Nothing may jump in the middle of it, or it sparkles when you move.
    float side = clamp(d / w, -1.0, 1.0);
    slope = 1.4 * side * in_ * keep;
    return in_ * keep;
}

// Courses of stones, each one shifted against those below. Gives the depth of the joints, how their sides
// lean along both axes, and a number for every stone.
float courses(vec2 at, vec2 size, float wide, vec2 px, out vec2 lean, out float stone) {
    float row = floor(at.y / size.y);
    float shifted = at.x + size.x * (0.5 * mod(row, 2.0) + 0.23 * (hash21(vec2(row, 3.7)) - 0.5));
    float across = groove(shifted, size.x, wide, px.x, lean.x), up = groove(at.y, size.y, wide, px.y, lean.y);
    stone = hash21(vec2(row, floor(shifted / size.x)));
    return max(across, up);
}

// Thin lines where a noise changes sign, like the veins in marble.
float veins(vec3 p, float footprint) {
    float n = noise3(p) - 0.5 + 0.5 * (noise3(p * 2.3 + 5.0) - 0.5) + 0.25 * (noise3(p * 5.1 + 9.0) - 0.5);
    return (1.0 - smoothstep(0.0, 0.055 + footprint, abs(n))) * 0.055 / (0.055 + footprint);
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
    bool stone = !figure && material != IRON && material != TIMBER && material != LIGHT && material != EMBER && material < VESSEL;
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
    // What light does is decided by how the surface really lies, and what it looks like by how it is worn.
    vec3 lean = vec3(0.0);
    float open = 1.0, polish = 0.0;
    vec3 T = flatways ? vec3(-1, 0, 0) : (a.x > a.z ? vec3(0, 0, 1) : vec3(-1, 0, 0)), B = flatways ? vec3(0, 0, 1) : vec3(0, 1, 0);
    bool dressed = shape == PLINTH || shape == CORNICE || shape == BALUSTER || shape == RAIL;
    if (stone) {
        // Everything here comes from where in the city a place is, and nothing from which way it faces. On a
        // round surface that changes with every pixel, and so would the pattern.
        if (even) {
            float tone = hash21(floor(uv / vec2(37.0, 18.5)) + (flatways ? 3.0 : a.x > a.z ? 17.0 : 31.0));
            albedo *= 1.0 + (tone - 0.5) * 0.05 * (1.0 - smoothstep(1.0, 4.0, pixel));
        }
        albedo *= 0.92 + 0.16 * fbm(W * vec3(0.021, 0.009, 0.021) + 1.0, near * 0.021);
        // Rain that never fell here: water has run down from every ledge.
        albedo *= mix(1.0, 0.90 + 0.20 * fbm(W * vec3(0.35, 0.006, 0.35) + 2.0, near * 0.35), smoothstep(0.9, 0.6, a.y));
        vec2 side = vec2(0.0);
        float joints = 0.0, own = 0.5;
        if (material == STREET && flatways) {
            // Polished slabs of 8 cubits, and a dark band after every fourth.
            joints = courses(uv, vec2(3.7), 0.030, px, side, own);
            vec2 band = abs(fract(uv / 14.8 + 0.5) - 0.5) * 14.8;
            vec2 in_ = 1.0 - smoothstep(vec2(0.42) - px, vec2(0.42) + px, band);
            float line = max(in_.x, in_.y) * (1.0 - smoothstep(0.5, 3.0, pixel));
            albedo *= 1.0 - 0.34 * line;
            albedo *= 1.0 + 0.16 * (own - 0.5) * (1.0 - smoothstep(0.3, 1.5, pixel));
            float vein = near < 0.12 ? veins(vec3(uv * 0.42, own * 40.0), near * 0.42) * (1.0 - smoothstep(0.05, 0.12, near)) : 0.0;
            albedo *= 1.0 - 0.11 * vein;
            polish = 0.55 + 0.35 * own;
        } else if (shape == ARCH || shape == ROUND) {
            // The stones of an arch all point to its middle.
            float rise = shape == ARCH ? -inHalf.y : 0.10 * inHalf.y, size = inHalf.x;
            vec2 from = vec2(inLocal.x, inLocal.y - rise);
            // One that is taller than wide is measured as if it were round.
            if (shape == ROUND) from.y *= inHalf.x / inHalf.y;
            float r = length(from), inner = (shape == ARCH ? 0.86 : 0.74) * size, ring = shape == ARCH ? size : inner * 1.22;
            if (from.y > 0.0 && r < ring) {
                float along = atan(from.x, from.y) * inner, step_ = inner * 3.14159 / (size > 60.0 ? 29.0 : 17.0);
                float w = max(length(dFdx(from)), length(dFdy(from))), s1, s2;
                joints = 0.7 * groove(along, step_, 0.003 * inner + 0.02, w, s1);
                own = hash21(vec2(floor(along / step_), seed * 91.0));
                // Where the ring ends and the wall begins.
                if (shape == ROUND) joints = max(joints, groove(r - ring + 0.01 * size, 4.0 * size, 0.003 * inner + 0.02, w, s2));
                side.x = 0.0;
                lean = vec3(0.0);
            } else {
                joints = courses(uv, vec2(9.25, 4.625), 0.06, px, side, own);
            }
            albedo *= 1.0 + 0.10 * (own - 0.5) * (1.0 - smoothstep(0.6, 3.0, near));
        } else if (even && !dressed) {
            // Courses of 10 cubits. From afar only every fourth can be told.
            joints = courses(uv, vec2(9.25, 4.625), 0.06, px, side, own);
            float s1, s2, wide = max(groove(uv.x, 37.0, 0.11, px.x, s1), groove(uv.y, 18.5, 0.11, px.y, s2));
            joints = max(joints, wide * 0.9);
            albedo *= 1.0 + 0.10 * (own - 0.5) * (1.0 - smoothstep(0.6, 3.0, pixel));
            // No two lie in quite the same plane.
            float tilt = 1.0 - smoothstep(0.2, 1.5, pixel);
            side += 0.045 * tilt * (vec2(fract(own * 17.3), fract(own * 41.7)) - 0.5);
        } else if (shape == FLUTED) {
            float s1;
            joints = groove(W.y, 18.5, 0.10, max(px.y, near), s1);
        }
        lean += (T * side.x + B * side.y) * (even ? 1.0 : 0.0) * 0.75;
        albedo *= 1.0 - 0.55 * joints;
        open = 1.0 - 0.6 * joints;
        // No polish reaches into a joint. It would draw bright threads that come and go.
        polish *= 1.0 - joints;
        if (dressed) {
            // Finer stone, rubbed smooth.
            albedo *= 1.04;
            polish = 0.25;
        }
        if (near < 0.25) {
            // Dressed with a point, and the sand shows where that has worn.
            vec3 at = inLocal + seed * 97.0;
            float close = 1.0 - smoothstep(0.05, 0.25, near);
            // Only so much sand that nobody sees where it ends, or a patch of it would walk along with you.
            float wear = fbm(at * 1.1, near * 1.1), sand = fbm(at * 12.0, near * 12.0) - 0.5;
            albedo *= 1.0 + close * ((wear - 0.5) * 0.18 + sand * (0.05 + 0.16 * sat(wear * 2.4 - 0.9)));
            polish *= 1.0 - 0.5 * close * sat(wear * 2.0 - 0.7);
            if (near < 0.03 && material != STREET) {
                // Pits that the light catches.
                float fine = 1.0 - smoothstep(0.008, 0.03, near);
                vec3 q = at * 9.0;
                lean += fine * 0.07 * (vec3(noise3(q), noise3(q + 31.0), noise3(q + 67.0)) - 0.5);
            }
        }
        if (shape == BLOCK || dressed) {
            // Edges are paler, where hands and time have been, and here and there something is chipped off.
            vec3 far = shape == BLOCK ? inHalf - abs(inLocal) : vec3(1e3);
            float second = min(max(far.x, far.y), min(max(far.y, far.z), max(far.x, far.z)));
            float bevel = min(0.45, 0.22 * min(inHalf.x, min(inHalf.y, inHalf.z)));
            float rub = shape == BLOCK ? 1.0 - smoothstep(0.0, bevel * 2.2 + near, second) : 0.0;
            albedo *= 1.0 + 0.16 * rub * (1.0 - smoothstep(0.2, 1.0, near));
        }
        // Under the street the same stone has gone dark and wet.
        float sunk = (1.0 - smoothstep(-130.0, -6.0, height)) * inside;
        // And so it does wherever a district falls apart.
        float spoilt = smoothstep(0.35, 1.0, district.y) * inside;
        sunk = max(sunk, spoilt * 0.85);
        float stain = sunk > 0.0 ? smoothstep(0.35, 0.65, fbm(W * vec3(0.05, flatways ? 0.05 : 0.006, 0.05) + 7.0, near * 0.05)) : 0.0;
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
            polish *= 1.0 - crack;
            glow += GLOW * 0.9 * crack * crack * district.w * smoothstep(0.15, 0.6, district.y) * (0.75 + 0.25 * sin(F.time * 1.3 + inward * 0.02));
        }
        if (material == STREET) {
            // A little darker than the walls: nobody should have to squint at the ground.
            albedo *= 0.62;
            wet = max(wet, polish);
            polish = 0.0;
        }
        if (shape == ARCH && mark == GILDED) {
            float r = length(vec2(inLocal.x, inLocal.y + inHalf.y)) / inHalf.x;
            gold = 1.0 - smoothstep(0.0, 1.0, (r - 0.872) * inHalf.x / max(near, 1e-3) + 0.5);
        }
    } else if (figure) {
        // Marble, paler than the walls. Folds are dark with dust, and what stands out is rubbed bright.
        albedo = vec3(0.60, 0.58, 0.545);
        bool great = shape == COLOSSUS || shape == WING && inHalf.y > 30.0;
        float scale = great ? 0.045 : 2.2 / max(inHalf.x, 0.5);
        vec3 at = inLocal * scale + seed * 61.0;
        float foot = near * scale;
        albedo *= great ? 0.97 + 0.06 * fbm(at * 0.5, foot * 0.5) : 0.94 + 0.12 * fbm(at * 0.9, foot * 0.9);
        float vein = veins(at * vec3(0.9, 0.45, 0.9) + 1.7 * noise3(at * 0.4), foot);
        albedo *= mix(vec3(1.0), vec3(0.80, 0.81, 0.84), vein * (great ? 0.0 : 0.8));
        open = inWorn.x;
        float rub = (inWorn.y - 0.5) * 2.0;
        albedo *= mix(vec3(0.60, 0.565, 0.52), vec3(1.0), smoothstep(0.05, 0.75, open));
        albedo *= 1.0 + 0.16 * max(rub, 0.0) + 0.30 * min(rub, 0.0);
        // Dust lies on what faces up.
        float dust = smoothstep(0.35, 0.9, N.y) * (0.5 + 0.5 * fbm(at * 3.0, foot * 3.0));
        albedo = mix(albedo, vec3(0.60, 0.575, 0.535), 0.45 * dust);
        polish = (1.0 - dust) * smoothstep(0.2, 0.8, open) * (great ? 0.35 : 0.75);
        if (great) {
            // Nobody has a stone this large. The joints say how large it is.
            vec3 la = abs(inLocalNormal);
            vec2 on = la.x > la.z ? inLocal.zy : inLocal.xy, lp = vec2(near), side;
            float own, joints = courses(on, vec2(21.0, 11.5), 0.17, lp, side, own);
            albedo *= (1.0 - 0.60 * joints) * (1.0 + 0.16 * (own - 0.5) * (1.0 - smoothstep(0.8, 4.0, near)));
            lean.y += side.y * 0.5;
        }
        if (near < 0.06) {
            // Marks of the rasp, and the crystals of the marble.
            float close = 1.0 - smoothstep(0.015, 0.06, near);
            vec3 q = inLocal * 7.0 + seed * 31.0;
            lean += close * 0.12 * (vec3(noise3(q), noise3(q + 31.0), noise3(q + 67.0)) - 0.5);
            albedo *= 1.0 + close * 0.10 * (fbm(inLocal * 24.0, near * 24.0) - 0.5);
        }
        float sunk = (1.0 - smoothstep(-130.0, -6.0, height)) * inside;
        albedo *= mix(1.0, 0.45, max(sunk, 0.8 * smoothstep(0.35, 1.0, district.y) * inside));
    } else if (material == TIMBER) {
        float grain = fbm(vec3(inLocal.xz * 3.0, inLocal.y * 3.0) * (inHalf.y > max(inHalf.x, inHalf.z) ? vec3(1, 1, 0.05) : vec3(0.3, 0.3, 1)) + seed * 50.0, near * 3.0);
        albedo = vec3(0.150, 0.112, 0.082) * (0.55 + 0.9 * grain);
        if (shape == DOOR) {
            // Five planks to a leaf, each from another tree, with the grain running up. Must match `door` in
            // crates/render/src/masonry.rs.
            float wide = 0.74 * inHalf.x / 5.0, plank = floor(inLocal.x / wide), up = inLocal.y + inHalf.y;
            float own = hash21(vec2(plank, seed * 91.0)), shift = own * 40.0;
            float rings = fbm(vec3(inLocal.x * 9.0 + shift + 0.6 * noise3(vec3(inLocal.xy * vec2(1.5, 0.5), shift)), up * 0.45, shift), near * 9.0);
            float fibre = fbm(vec3(inLocal.x * 42.0, up * 1.6, shift), near * 42.0);
            albedo = mix(vec3(0.070, 0.048, 0.033), vec3(0.165, 0.118, 0.080), smoothstep(0.30, 0.70, rings)) * (0.78 + 0.44 * own) * (0.80 + 0.40 * fibre);
            // Grey and worn at the foot, where the wet comes from, and dark between the planks.
            albedo = mix(albedo, vec3(0.085, 0.076, 0.068) * (0.7 + 0.6 * fibre), 0.75 * smoothstep(1.3, 0.0, up + 0.9 * rings - 0.3));
            open = smoothstep(0.30 * inHalf.z, 0.78 * inHalf.z, inLocal.z);
            albedo *= mix(0.25, 1.0, open);
            polish = 0.10 * open;
        }
        vec3 far = inHalf - abs(inLocal);
        float second = min(max(far.x, far.y), min(max(far.y, far.z), max(far.x, far.z)));
        if (shape != DOOR) albedo *= 1.0 + 0.5 * (1.0 - smoothstep(0.02, 0.12 + near, second)) * (1.0 - smoothstep(0.05, 0.3, near));
    } else if (material == IRON) {
        float beaten = near < 0.3 ? fbm(inLocal * 2.6 + seed * 40.0, near * 2.6) : 0.5;
        albedo = mix(vec3(0.055, 0.054, 0.058), vec3(0.105, 0.066, 0.045), smoothstep(0.48, 0.75, beaten));
        polish = 0.5 - 0.4 * smoothstep(0.48, 0.75, beaten);
        wet = 0.18;
    } else if (material == VESSEL) {
        // Smoother than anything else in the city, and darker.
        albedo = vec3(0.34, 0.335, 0.33) * (0.96 + 0.08 * fbm(vec3(inLocal.y * 0.012, inLocal.xz * 0.003), pixel * 0.012));
        wet = 0.35;
        // Plates, so thin between them that you have to know.
        vec3 on = inLocal / inHalf.y;
        float round_ = max(length(on.xz), 0.05), turnAt = atan(on.z, on.x), s1, s2;
        float plate = max(groove(inLocal.y, inHalf.y / 5.5, 0.35, near, s1),
                          groove(turnAt * round_ * inHalf.y + 1.7 * floor(inLocal.y / inHalf.y * 5.5) * 13.0, round_ * inHalf.y * 6.28318 / 18.0, 0.35, near, s2) * step(0.3, round_));
        albedo *= 1.0 - 0.40 * plate;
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
    } else if (material == FLAME) {
        // Whatever shines by itself, whoever pays for the light. Hottest where you look into the middle of it.
        float deep = pow(sat(dot(N, V)), 1.5), up = sat(0.5 + 0.5 * inLocal.y / inHalf.y);
        float lick = mark == 0 ? noise3(vec3(inLocal.xz / inHalf.xz * 1.6, up * 3.0 - F.time * 2.6 + seed * 40.0)) : 0.0;
        albedo = vec3(0.02);
        glow = mark == 1 ? GOLD * (0.35 + 0.75 * deep)
             : mark == 3 ? vec3(3.4, 2.7, 1.7) * (0.45 + 0.8 * deep)
             : mark == 2 ? vec3(1.0, 0.76, 0.44) * (0.35 + 0.95 * deep)
             : mix(vec3(0.95, 0.17, 0.015), vec3(1.75, 1.05, 0.33), smoothstep(0.15, 0.95, deep * (1.15 - 0.75 * up) + 0.55 * (lick - 0.5))) * mix(1.55, 0.95, up);
    } else if (material == CAP) {
        // Alive, and so it does not look like anything else here.
        float gills = 0.5 + 0.5 * sin(atan(inLocal.z, inLocal.x) * 34.0);
        albedo = mix(vec3(0.52, 0.47, 0.38), vec3(0.30, 0.22, 0.16), N.y < 0.0 ? 0.4 + 0.6 * gills : 0.5 * smoothstep(0.35, 0.7, noise3(inLocal * 24.0 / max(inHalf.x, 0.05) * 0.1 + seed * 50.0)));
        glow = vec3(0.030, 0.050, 0.042) * (1.0 - lit * 0.8) * (N.y < 0.0 ? 1.6 : 0.7);
        polish = 0.2;
    } else if (material == CLOTH) {
        vec2 thread = (abs(inLocalNormal.y) > 0.7 ? inLocal.xz : inLocal.xy + inLocal.z) / 0.006;
        float weave = mix(0.5 + 0.5 * sin(thread.x) * sin(thread.y), 0.5, smoothstep(0.15, 0.5, near / 0.006));
        albedo = vec3(0.50, 0.455, 0.385) * (0.82 + 0.3 * weave) * (0.85 + 0.3 * fbm(inLocal * 9.0 + seed * 20.0, near * 9.0));
        if (mark == 1) {
            // Somebody has written on it.
            float line = fract(inLocal.z / 0.022), word = noise3(vec3(inLocal.x * 120.0, floor(inLocal.z / 0.022) * 7.0, seed * 9.0));
            albedo = vec3(0.60, 0.56, 0.47) * (1.0 - 0.6 * smoothstep(0.35, 0.5, line) * smoothstep(0.75, 0.6, line) * smoothstep(0.35, 0.45, word) * (1.0 - smoothstep(0.004, 0.02, near)));
        }
    }

    // ---- Light ----
    vec3 M = normalize(N + lean - N * dot(N, lean));
    float ndl = dot(M, F.sun) * step(0.0, dot(N, F.sun));
    float facing = max(ndl, 0.0), sun = 0.0;
    if (facing > 0.0 && inside > 0.0) sun = (even ? sunOn(inPos, N, facing) : sunlit(inPos, N) * smoothstep(0.0, 0.12, ndl)) * inside * lit;
    // A wall that the light only grazes would be dark, and all walls are grazed here.
    float strength = mix(facing, 1.0, 0.22) * step(1e-4, facing);
    // But a figure has to be modelled by it, and what is deep in a fold sees less of the sun as well.
    if (figure) strength = facing * mix(0.35, 1.0, open) * 0.92;
    vec3 color = albedo * SUN_COLOR * strength * sun;
    vec3 fill = fillOn(M, powerAt(height), inside, height, lit) * mix(0.30, 1.0, open);
    // The mains, along both walls of the underlayer.
    if (lit > 0.0 && height < 4.0 && inside > 0.0 && F.across + inPos.z < 500.0) {
        for (int i = 0; i < 2; i++) {
            vec2 to = vec2(-462.5 - height, (i == 0 ? -264.0 : 264.0) - (F.across + inPos.z));
            float r = length(to) + 0.5;
            fill += GLOW * (0.25 + sat(dot(N.yz, to / r))) * 20.0 / (r + 8.0) * exp(-r / 240.0) * inside * lit;
        }
    }
    color += albedo * fill * 0.34;
    vec3 mirror = reflect(-V, M);
    float fresnel = 0.05 + 0.75 * pow(1.0 - sat(dot(M, V)), 5.0);
    if (polish > 0.0 && inside > 0.0) {
        // Rubbed stone: a soft shine from the sun, and a wide one from the end of the hall.
        float half_ = sat(dot(M, normalize(V + F.sun)));
        color += polish * SUN_COLOR * sun * step(1e-4, facing) * (0.16 * pow(half_, 28.0) + 0.05 * pow(half_, 7.0)) * open;
        color += polish * HEART * (0.10 + 1.2 * fresnel) * pow(sat(0.5 - 0.5 * mirror.x), 5.0) * 0.55 * mix(0.15, 1.0, powered) * inside * open * lit;
    }
    // What is polished holds a long reflection of the light at the end of the hall.
    color += wet * fresnel * HEART * 2.6 * pow(sat(-mirror.x), 24.0) * mix(0.15, 1.0, powered) * inside;
    color += wet * fresnel * SUN_COLOR * sun * pow(sat(dot(mirror, F.sun)), 50.0) * 2.0;
    float bounce = inside * (dot(albedo, vec3(0.33)) + wet * fresnel);
    bounce *= mix(0.05, 1.0, lit);
    if (inside > 0.0) bounce *= litAround(inPos, M, mirror, wet * 0.6) * mix(0.35, 1.0, open);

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
    color += albedo * LAMP * mix(2.3, mix(3.0, 1.5, powerAt(height)), lit) * lampOn(inPos, M) * mix(0.4, 1.0, open);

    vec3 glows = glowsOn(inPos, M);
    color += albedo * glows * mix(0.5, 1.0, open);

    if (gold > 0.0) {
        // Leaf: it takes its light from the same places, and gives a little more than it takes.
        vec3 leaf = GOLD * (0.34 + 0.50 * sun * strength + 0.35 * pow(sat(dot(N, V)), 3.0)) * mix(0.35, 1.0, powerAt(height)) * mix(0.14, 1.0, lit) * mix(0.5, 1.0, inside) + GOLD * (glows + LAMP * 1.2 * lampOn(inPos, M)) * 0.5;
        color = mix(color, leaf, gold);
        bounce *= 1.0 - gold;
    }
    float dimmer = mix(1.0, 0.45, centreAt(inward));
    outColor = vec4(color * dimmer + glow, bounce * dimmer);
    outNormal = vec4(N * 0.5 + 0.5, 1.0);
}
