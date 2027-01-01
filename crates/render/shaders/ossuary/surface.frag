#version 460
#include "common.glsl"
#include "shadow.glsl"
#include "ossuary/light.glsl"

layout(location = 0) centroid in vec3 inPos;
layout(location = 1) centroid in vec3 inNormal;
layout(location = 2) centroid in vec3 inLocal;
layout(location = 3) centroid in vec3 inLocalNormal;
layout(location = 4) flat in vec3 inHalf;
layout(location = 5) flat in uint inTag;

// a: how much of this light ambient occlusion must leave alone
layout(location = 0) out vec4 outColor;
layout(location = 1) out vec4 outNormal;

// Must match `Material` in crates/world/src/styles/ossuary.rs.
const uint BONE = 0, MEMBRANE = 1, NACRE = 2, JASPER = 3, TENDON = 4, LANTERN = 5, HUSK = 6, PEARL = 7;

// Noise and its slope: yzw is the gradient.
vec4 sloped(vec3 p) {
    vec3 i = floor(p), f = fract(p);
    vec3 u = f * f * (3.0 - 2.0 * f), du = 6.0 * f * (1.0 - f);
    float a = hash31(i), b = hash31(i + vec3(1, 0, 0)), c = hash31(i + vec3(0, 1, 0)), d = hash31(i + vec3(1, 1, 0));
    float e = hash31(i + vec3(0, 0, 1)), g = hash31(i + vec3(1, 0, 1)), h = hash31(i + vec3(0, 1, 1)), k = hash31(i + vec3(1, 1, 1));
    float kx = b - a, ky = c - a, kz = e - a;
    float kxy = a - b - c + d, kyz = a - c - e + h, kzx = a - b - e + g, kxyz = -a + b + c - d + e - g - h + k;
    return vec4(a + kx * u.x + ky * u.y + kz * u.z + kxy * u.x * u.y + kyz * u.y * u.z + kzx * u.z * u.x + kxyz * u.x * u.y * u.z,
                du * (vec3(kx, ky, kz) + u.yzx * vec3(kxy, kyz, kzx) + u.zxy * vec3(kzx, kxy, kyz) + kxyz * u.yzx * u.zxy));
}

// 1 for a pattern much coarser than a pixel, 0 for one that would only shimmer.
float visible(float size, float pixel) { return 1.0 - smoothstep(0.2, 0.7, pixel / size); }

// Colour of a film of pearl of a given thickness, seen at an angle: rose, then ice, with a little
// gold. A true film would also pass through green, which on bone looks like mould.
vec3 film(float thickness, float cosine) {
    float path = 6.2832 * thickness * sqrt(1.0 - (1.0 - cosine * cosine) * 0.42);
    vec3 tint = mix(vec3(1.25, 0.72, 0.80), vec3(0.62, 0.98, 1.32), 0.5 + 0.5 * cos(path));
    return mix(tint, vec3(1.32, 0.95, 0.72), 0.35 + 0.35 * cos(path * 1.7 + 2.0));
}

// Round holes scattered through solid bone, about one in every unit of `p`. 1 inside them.
float pores(vec3 p) {
    vec3 cell = floor(p);
    float pick = hash31(cell);
    vec3 off = fract(p) - 0.5 - (vec3(pick, fract(pick * 17.0), fract(pick * 41.0)) - 0.5) * 0.5;
    float radius = 0.08 + 0.2 * fract(pick * 71.0);
    return smoothstep(radius, radius * 0.6, length(off));
}

// Distance from the rim of the nearest hole in a worn wall, negative inside it. The holes are those
// of `lace` in crates/render/src/styles/ossuary.rs: the mesh alone is too coarse to shade them by.
const vec4 HOLES[8] = vec4[](vec4(-46, 8, 31, 58), vec4(47, -14, 28, 50), vec4(2, 66, 15, 21), vec4(1, -62, 17, 25),
                             vec4(-44, -73, 24, 14), vec4(45, 62, 22, 17), vec4(-34, 80, 14, 9), vec4(47, -80, 18, 9));
float rimDistance(vec2 p, out float which) {
    float nearest = 1e3;
    which = 0.0;
    for (int i = 0; i < 8; i++) {
        vec2 q = p - HOLES[i].xy, r = HOLES[i].zw;
        q -= round(q / 185.0) * 185.0;
        float near = length(q / r);
        float d = near * (near - 1.0) / max(length(q / (r * r)), 1e-4);
        if (d < nearest) which = float(i);
        nearest = min(nearest, d);
    }
    return nearest;
}

// How much sunlight comes out of this side of something that has the sun behind it.
vec3 lightThrough(vec3 pos, vec3 density) {
    vec3 side = normalize(cross(F.sun, vec3(0.0, 0.0, 1.0)));
    int cascade = cascadeAt(pos);
    float spread = max(0.9, cascade < 0 ? 0.0 : F.shadowTexel[cascade] * 0.8);
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        vec2 o = vec2(i & 1, i >> 1) * 2.0 - 1.0;
        vec3 q = pos + (side * o.x + cross(side, F.sun) * o.y) * spread;
        sum += exp(-solidTowardsSun(q) * density);
    }
    return sum * 0.25;
}

void main() {
    uint material = (inTag >> 8) & 0xffu;
    vec3 base = normalize(inNormal);
    vec3 N = base;
    float dist = max(length(inPos), 1e-3);
    vec3 V = -inPos / dist;
    float inward = F.inward - inPos.x;
    float height = F.height + inPos.y;
    // Metres from the gate, the street and the middle of the nave: patterns hold on to this, so
    // they run on from one piece to the next.
    vec3 w = vec3(inward, height, inPos.z + F.across);
    float pixel = max(length(dFdx(inPos)), length(dFdy(inPos)));

    // The skin behind the holes of a wall belongs to the same piece as the bone around them.
    bool lace = material == BONE && inHalf.z == 30.0;
    float hole = 0.0;
    float rim = lace ? rimDistance(inLocal.xy / inHalf.xy * 92.7, hole) : 0.0;
    float skin = smoothstep(0.0, 9.0, -rim);
    float open = lace ? smoothstep(-26.0, 20.0, inLocal.z) * mix(1.0, 0.75, skin) : 1.0;

    vec3 albedo = vec3(0.72, 0.62, 0.52);
    vec3 f0 = vec3(0.045);
    float gloss = 0.8;
    float pearl = 0.0;              // strength of the film of pearl
    float lumps = 0.10;             // how uneven the surface is
    vec3 density = FLESH / 9.0;     // how fast light dies inside, per metre
    vec3 flesh = vec3(1.0, 0.50, 0.30);
    vec3 glow = vec3(0.0);
    vec3 held = vec3(0.0);          // light the film of pearl keeps and gives back slowly
    float thickness = -1.0;         // of that film; chosen below unless a material does

    vec4 big = sloped(w * 0.045);
    vec4 mid = sloped(w * 0.23 + 11.0);
    vec4 fine = sloped(w * 1.7 + 5.0);
    float fm = visible(4.0, pixel), ff = visible(0.6, pixel);
    float stain = mix(0.5, mid.x, fm) * 0.5 + big.x * 0.5;

    if (material == BONE) {
        albedo = mix(vec3(0.60, 0.47, 0.38), vec3(0.90, 0.84, 0.76), smoothstep(0.3, 0.6, stain));
        float pits = max(pores(w * 0.22) * visible(1.5, pixel), pores(w * 1.9 + 7.0) * visible(0.15, pixel));
        pits *= smoothstep(0.35, 0.65, big.x);
        albedo *= 1.0 - 0.35 * pits;
        pearl = 0.7 * (1.0 - pits);
        held = vec3(0.015, 0.018, 0.032) * powerAt(height);
    } else if (material == MEMBRANE) {
        skin = 1.0;
        pearl = 0.25;
        gloss = 0.75;
    } else if (material == NACRE) {
        // Laid down in layers, and worn through them: every contour is the edge of one.
        float level = (sloped(w * vec3(0.022, 0.04, 0.040)).x * 1.3 + mid.x * 0.20 * fm + fine.x * 0.02 * ff) * 20.0;
        float crisp = 1.0 - smoothstep(0.08, 0.40, fwidth(level));
        float layer = mix(level, floor(level) + smoothstep(0.0, 0.25, fract(level)), crisp);
        thickness = 0.9 + 0.15 * layer;
        float ridge = crisp * (1.0 - smoothstep(0.0, 0.11, abs(fract(level) - 0.12)));
        albedo = vec3(0.60, 0.60, 0.64) * (1.0 - 0.20 * ridge);
        pearl = 1.0;
        gloss = 0.95;
        lumps = 0.05;
        held = vec3(0.092, 0.104, 0.142) * powerAt(height);
    } else if (material == PEARL) {
        albedo = vec3(0.74, 0.72, 0.74);
        pearl = 1.0;
        gloss = 0.95;
        lumps = 0.06;
        // The gate is one pearl, and the largest there is. It has kept more light than the others.
        bool gate = inHalf.y > 300.0;
        held = (gate ? vec3(0.190, 0.165, 0.160) : vec3(0.040, 0.048, 0.070)) * powerAt(height);
        if (gate) thickness = 0.8 + 0.9 * noise3(w * vec3(0.012, 0.005, 0.005));
    } else if (material == JASPER) {
        albedo = mix(vec3(0.10, 0.018, 0.014), vec3(0.30, 0.050, 0.030), smoothstep(0.35, 0.7, stain));
        gloss = 0.95;
        density = FLESH / 4.0;
        lumps = 0.35;
    } else if (material == TENDON) {
        albedo = vec3(0.50, 0.27, 0.20);
        density = FLESH / 3.0;
    } else if (material == LANTERN) {
        glow = mix(vec3(1.9, 0.20, 0.05), vec3(2.8, 1.7, 0.95), powerAt(height)) * (0.45 + 0.55 * sat(dot(N, V)));
    } else {
        albedo = mix(vec3(0.44, 0.38, 0.38), vec3(0.62, 0.55, 0.52), smoothstep(0.3, 0.7, stain));
        pearl = 0.5;
        if (inHalf.z == 90.0) open = smoothstep(-95.0, 30.0, inLocal.z);
        // Around the gate the wall is thin, and what shines inside shows through in spokes.
        vec2 spoke = vec2(w.z, w.y - 200.0);
        float away = length(spoke);
        float fibre = noise3(vec3(spoke / max(away, 1.0) * 26.0, away * 0.0025));
        fibre = smoothstep(0.30, 0.85, fibre * 0.75 + 0.25 * noise3(vec3(spoke / max(away, 1.0) * 70.0, away * 0.004)));
        float near = exp(-max(away - 330.0, 0.0) / 190.0);
        glow = mix(vec3(0.55, 0.05, 0.03), vec3(1.5, 0.52, 0.22), near) * near * (0.12 + fibre * fibre);
    }

    if (skin > 0.0) {
        // Veins stand in the way of the light.
        float stem = abs(fract(w.y * 0.011 + big.x * 0.8 + mid.x * 0.03) - 0.5);
        float twig = abs(fract(w.y * 0.05 + big.x * 1.1 + mid.x * 0.12) - 0.5);
        float veins = mix(0.9, smoothstep(0.0, 0.16, stem) * (0.8 + 0.2 * smoothstep(0.0, 0.25, twig)), fm);
        albedo = mix(albedo, vec3(0.70, 0.46, 0.36), skin);
        density = mix(density, FLESH / 16.0, skin);
        flesh *= mix(vec3(1.0), mix(vec3(0.72, 0.42, 0.36), vec3(1.0), veins) * (0.7 + 0.6 * big.x), skin);
        if (lace) {
            // Each window has its own share of light, and many have none.
            float share = hash31(vec3(floor(w.xy / 185.0), hole + 17.0 * step(0.0, w.z)));
            float lit = smoothstep(0.45, 1.0, share) * (0.88 + 0.12 * sin(F.time * 0.6 + share * 40.0));
            glow = mix(vec3(1.0, 0.20, 0.08), vec3(1.0, 0.42, 0.18), lit) * lit * 1.3 * (0.7 + 0.3 * veins)
                 * skin * skin * powerAt(height);
        }
    }

    vec3 slope = big.yzw * 0.5 + mid.yzw * fm * 0.6 + fine.yzw * ff * 0.5;
    slope.x = -slope.x;
    slope -= N * dot(slope, N);
    N = normalize(N - slope * lumps * 0.5);

    float nv = sat(dot(N, V));
    if (thickness < 0.0) thickness = 1.1 + big.x * 0.9 + mid.x * 0.12;
    vec3 sheen = film(thickness, nv);
    f0 = mix(f0, (material == PEARL ? 0.34 : 0.16) * sheen, pearl);

    vec3 fresnel = f0 + (max(vec3(gloss), f0) - f0) * pow(1.0 - nv, 5.0);

    // Light from everywhere.
    vec3 color = albedo * glowFrom(N, height, inward, 1.0);
    vec3 bounce = reflect(-V, N);
    vec3 mirror = glowFrom(bounce, height, inward, 1.0 - gloss);
    // The air shader adds real reflections to polished floors.
    bool polished = material == NACRE && base.y > 0.7;
    if (polished) mirror = vec3(0.0);
    else if (height < -20.0) mirror = gapsIn(bounce, w, mirror, 0.6);
    else if (material != HUSK) mirror = naveIn(bounce, w, mirror, 0.25 * (1.0 - gloss)) * 1.5;
    color += mirror * fresnel * mix(0.5, 1.3, gloss);
    color *= open * mix(open, 1.0, 0.3);
    // More of it leaks out at the edges, which draws every pearly thing in a cool line.
    color += held * sheen * sheen * open * (1.0 + 3.5 * pow(1.0 - nv, 3.0) * float(!polished));

    // No sun ever reaches the outside of the city, or the walls that face away from it: there is
    // solid matter behind them, which the shadow map knows nothing about.
    bool wall = lace || inHalf.z == 24.0;
    bool buried = material == HUSK || (wall && w.z > 0.0 && abs(base.y) < 0.8);
    vec3 sunlight = buried ? vec3(0.0) : SUNLIGHT;
    // Sunlight: on the surface, wrapped around its edge, and through it.
    float facing = dot(N, F.sun);
    float lit = facing > -0.3 ? sunlit(inPos, base) : 0.0;
    vec3 wrap = vec3(0.45, 0.22, 0.12);
    vec3 direct = max((facing + wrap) / (1.0 + wrap), 0.0) * lit;
    color += albedo * mix(vec3(1.0), sheen, pearl * 0.4) * sunlight * direct * mix(0.36, 0.22, pearl);
    vec3 halfway = normalize(V + F.sun);
    float tight = mix(20.0, 420.0, gloss * gloss);
    float spark = pow(sat(dot(N, halfway)), tight) * (tight + 8.0) / 25.0;
    color += sunlight * spark * f0 * lit * step(0.0, facing);
    if (!wall && material != HUSK) {
        float ahead = sat(dot(-V, F.sun));
        color += flesh * sunlight * lightThrough(inPos, density) * (0.07 + 0.20 * ahead * ahead);
    }

    // The pearls that line the street, one at every joint. Only the nearest on each side matters.
    if (abs(height) < 60.0 && inward > 0.0) {
        float along = inward - round(inward / 46.25) * 46.25;
        for (float side = -1.0; side <= 1.0; side += 2.0) {
            vec3 d = vec3(along, 5.5 - height, side * 50.0 - w.z);
            float dd = dot(d, d);
            float turned = sat(dot(N, d) / sqrt(dd + 0.1) * 0.7 + 0.3);
            color += albedo * vec3(1.0, 0.60, 0.33) * 32.0 * turned / (dd + 14.0) * smoothstep(3000.0, 1200.0, dd);
        }
    }

    // The lamp you carry.
    if (F.lamp > 0.0) {
        float cone = smoothstep(0.80, 0.97, dot(-V, F.forward));
        vec3 warm = vec3(1.0, 0.80, 0.58) * 90.0 * cone / (dist * dist + 9.0) * smoothstep(420.0, 60.0, dist);
        float spec = pow(nv, mix(12.0, 160.0, gloss * gloss)) * gloss;
        color += warm * (albedo * nv + f0 * spec);
    }

    float share = max(glow.r, max(glow.g, glow.b));
    share = share / (share + max(color.r, max(color.g, color.b)) + 1e-4);
    outColor = vec4(color + glow, share);
    // a: whether the air shader should add a reflection
    outNormal = vec4((polished ? N : base) * 0.5 + 0.5, polished ? 1.0 : 0.0);
}
