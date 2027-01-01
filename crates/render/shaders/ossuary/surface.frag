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
const uint BONE = 0, MEMBRANE = 1, NACRE = 2, JASPER = 3, TENDON = 4, LANTERN = 5, HUSK = 6, PEARL = 7,
           WINDOW = 8, EMBER = 9;
// And these its shapes.
const uint SOCKET = 8, FLOW = 9, MOUTH = 11, PLEATS = 15;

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

// Threads in a skin: thick ones side by side along `p.x`, which split into thinner ones as `p.y`
// grows from 0 to 1. 1 in the clear, 0 on a thread.
float veinsAt(vec2 p, float bend, float pixel) {
    float stem = abs(fract(p.x + bend) - 0.5);
    float twig = abs(fract(p.x * 3.0 + bend * 2.2 + 0.25) - 0.5);
    float clear = smoothstep(0.0, 0.09 - 0.04 * p.y, stem);
    clear *= mix(1.0, smoothstep(0.0, 0.14, twig) * 0.5 + 0.5, smoothstep(0.2, 0.6, p.y));
    return mix(0.85, clear, visible(0.15, pixel));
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

// Light that pours out of the gate and runs along the outside of the wall, and starlight from
// above. Both graze the surface, so they show every fold of it.
vec3 outsideLight(vec3 w, vec3 N, vec3 V, vec3 f0) {
    // From a point in front of the gate. `w` counts inwards, and the world's X outwards.
    vec3 d = (vec3(-210.0, 250.0, 0.0) - w) * vec3(-1.0, 1.0, 1.0);
    float far = max(length(d), 1.0);
    vec3 L = d / far;
    float fade = 1.0 / (1.0 + far * far / 160000.0);
    vec3 warm = vec3(1.0, 0.42, 0.20) * 1.6 * fade;
    float spark = pow(sat(dot(N, normalize(V + L))), 40.0);
    vec3 stars = vec3(0.10, 0.13, 0.20) * sat(dot(N, vec3(0.30, 0.62, -0.72)));
    return warm * (sat(dot(N, L) * 0.85 + 0.15) + 4.0 * spark * f0) + stars;
}

void main() {
    uint shape = inTag & 0xffu;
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
    float power = powerAt(height);

    vec3 albedo = vec3(0.72, 0.62, 0.52);
    vec3 f0 = vec3(0.045);
    float gloss = 0.8;
    float pearl = 0.0;              // strength of the film of pearl
    float lumps = 0.06;             // how uneven the surface is
    float skin = 0.0;               // 1 where there is only skin
    float open = 1.0;               // how much of the light around gets here
    vec3 density = FLESH / 9.0;     // how fast light dies inside, per metre
    vec3 flesh = vec3(1.0, 0.50, 0.30);
    vec3 glow = vec3(0.0);
    vec3 held = vec3(0.0);          // light the film of pearl keeps and gives back slowly
    float thickness = -1.0;         // of that film; chosen below unless a material does

    // Everything here grew upwards, so its grain is drawn out that way.
    vec4 big = sloped(w * vec3(0.045, 0.018, 0.045));
    vec4 mid = sloped(w * vec3(0.30, 0.075, 0.30) + 11.0);
    vec4 fine = sloped(w * vec3(1.9, 0.5, 1.9) + 5.0);
    float fm = visible(3.3, pixel), ff = visible(0.5, pixel);
    float grain = big.x * 0.5 + mix(0.5, mid.x, fm) * 0.35 + mix(0.5, fine.x, ff) * 0.15;

    bool wall = shape == FLOW;
    // In the grooves of a wall it is dark.
    if (wall) open = smoothstep(-12.0, 4.0, inLocal.z);

    bool socket = shape == SOCKET;
    vec2 cup = vec2(0.0);
    float rim = 1.0;
    if (socket) {
        cup = inLocal.xy / inHalf.xy;
        cup.x /= 0.82 * (1.0 - 0.20 * cup.y / max(length(cup), 1e-3));
        rim = length(cup);
        skin = smoothstep(0.56, 0.46, rim);
        // Dark at the foot of the rim, inside and outside.
        open = mix(smoothstep(0.46, 0.60, rim), 1.0, 0.25) * mix(0.35, 1.0, smoothstep(1.0, 0.80, rim));
    }

    if (material == BONE || material == WINDOW) {
        albedo = mix(vec3(0.58, 0.44, 0.36), vec3(0.92, 0.84, 0.76), smoothstep(0.25, 0.60, grain));
        // Walls are the older, darker flesh that the ribs stand out from.
        if (wall) albedo *= vec3(0.56, 0.44, 0.44);
        pearl = wall ? 0.5 : 0.8;
        held = vec3(0.016, 0.017, 0.030) * power;
    } else if (material == MEMBRANE) {
        skin = 1.0;
        pearl = 0.3;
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
        lumps = 0.04;
        albedo *= film(thickness, 1.0);
        held = vec3(0.092, 0.104, 0.142) * power;
    } else if (material == PEARL) {
        albedo = vec3(0.74, 0.72, 0.74);
        pearl = 1.0;
        gloss = 0.95;
        lumps = 0.03;
        held = vec3(0.040, 0.048, 0.070) * power;
    } else if (material == JASPER || material == EMBER) {
        albedo = mix(vec3(0.13, 0.016, 0.012), vec3(0.42, 0.060, 0.032), smoothstep(0.3, 0.65, grain));
        gloss = 0.95;
        f0 = vec3(0.085, 0.060, 0.055);
        density = FLESH / 4.0;
        lumps = 0.10;
    } else if (material == TENDON) {
        albedo = vec3(0.50, 0.27, 0.20);
        density = FLESH / 3.0;
    } else if (material == LANTERN) {
        glow = mix(vec3(1.9, 0.20, 0.05), vec3(2.8, 1.7, 0.95), power) * (0.45 + 0.55 * sat(dot(N, V)));
    } else {
        albedo = mix(vec3(0.44, 0.40, 0.43), vec3(0.62, 0.57, 0.60), grain) * (0.55 + 0.9 * noise3(w * vec3(0.0, 0.0011, 0.0023)));
        pearl = 0.7;
        if (shape == PLEATS) open = smoothstep(-46.0, 16.0, inLocal.z);
    }

    if (shape == MOUTH) {
        // The mouth of the city is the largest pearl there is, in rings like those of a tree. Light
        // soaks out through it from the nave: gold at the opening, and none at the outer lip.
        vec2 from = vec2(w.z / 232.0, (height - 245.0) / 255.0);
        float away = max(length(from) - 1.0, 0.0);
        vec3 inner = material == PEARL ? vec3(0.62, 0.29, 0.16) : vec3(0.40, 0.12, 0.10);
        vec3 outer = material == PEARL ? vec3(0.050, 0.055, 0.080) : vec3(0.012, 0.013, 0.022);
        held = mix(outer, inner, exp(-away * 2.4));
        thickness = 0.9 + 1.3 * away + 0.10 * sin(away * 17.0) + 0.2 * big.x;
        if (material == HUSK) open = smoothstep(-40.0, 50.0, inLocal.x);
    }

    if (skin > 0.0) {
        // On a window the threads fan out from its foot, like the ribs of a scallop or of a leaf.
        vec2 foot = cup + vec2(1e-5, 0.62);
        float veins = socket ? veinsAt(vec2(atan(foot.x, foot.y) * 2.6, length(foot) * 0.9), big.x * 0.35 + mid.x * 0.04, 2.6 * pixel / max(inHalf.x * length(foot), 1.0))
                             : veinsAt(vec2(w.x * 0.022, 0.7), big.x * 0.35, pixel * 0.022);
        albedo = mix(albedo, vec3(0.52, 0.22, 0.17), skin);
        density = mix(density, FLESH / 16.0, skin);
        flesh *= mix(vec3(1.0), vec3(1.0, 0.70, 0.62) * mix(vec3(0.90, 0.74, 0.68), vec3(1.0), veins), skin);
        if (material == WINDOW || material == EMBER) {
            // Each has its own share of the light behind it, and many have none.
            float own = fract(float(inTag >> 16) * 0.61803);
            float lit = material == WINDOW ? smoothstep(0.30, 0.95, own) : 0.7 * smoothstep(0.55, 1.0, own);
            lit *= 0.90 + 0.10 * sin(F.time * 0.6 + own * 40.0);
            float middle = 1.0 - smoothstep(0.0, 0.54, rim);
            vec3 edge = material == WINDOW ? vec3(1.05, 0.13, 0.055) : vec3(0.60, 0.050, 0.015);
            vec3 hot = material == WINDOW ? vec3(2.7, 1.30, 0.66) : vec3(1.7, 0.26, 0.07);
            glow = mix(edge, hot, middle * middle * (3.0 - 2.0 * middle)) * (0.10 + 0.90 * lit) * skin;
            // The threads are brighter, like the lead of a window turned to gold.
            glow += hot * (1.0 - veins) * (0.04 + 0.30 * lit) * (1.0 - 0.6 * middle) * skin;
            // It falls on the inside of the rim.
            glow += edge * lit * 0.6 * (1.0 - skin) * smoothstep(0.68, 0.54, rim);
        }
    }

    vec3 slope = big.yzw * vec3(1.0, 0.4, 1.0) * 0.4 + mid.yzw * vec3(1.0, 0.25, 1.0) * fm * 0.6 + fine.yzw * vec3(1.0, 0.25, 1.0) * ff * 0.4;
    if (dist < 45.0 && material != NACRE) {
        // Close up, bone turns out to be laid down in tiny beads.
        vec4 beads = sloped(w * vec3(11.0, 5.0, 11.0));
        float seen = visible(0.09, pixel) * smoothstep(45.0, 25.0, dist);
        slope += beads.yzw * vec3(1.0, 0.5, 1.0) * 2.4 * seen;
        albedo *= 1.0 + (beads.x - 0.5) * 0.45 * seen;
    }
    slope.x = -slope.x;
    slope -= N * dot(slope, N);
    N = normalize(N - slope * lumps);

    float nv = sat(dot(N, V));
    if (thickness < 0.0) thickness = 1.1 + big.x * 0.9 + mid.x * 0.12;
    vec3 sheen = film(thickness, nv);
    f0 = mix(f0, (material == PEARL ? 0.34 : wall ? 0.10 : 0.22) * sheen, pearl);

    vec3 fresnel = f0 + (max(vec3(gloss), f0) - f0) * pow(1.0 - nv, 5.0);

    // Light from everywhere. Skin also lets in what there is behind it.
    vec3 color = albedo * glowFrom(N, height, inward, 1.0);
    color += skin * flesh * vec3(0.85, 0.24, 0.16) * (0.3 + 0.9 * big.x) * glowFrom(-N, height, inward, 1.0);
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

    if (inward < 20.0) color += albedo * open * outsideLight(w, N, V, f0);

    // No sun ever reaches the outside of the city, or the walls that face away from it: there is
    // solid matter behind them, which the shadow map knows nothing about.
    bool buried = material == HUSK || ((wall || socket) && w.z > 0.0 && abs(base.y) < 0.8);
    vec3 sunlight = buried ? vec3(0.0) : SUNLIGHT;
    // Grooves are narrower than the shadow map can see.
    if (wall) sunlight *= open * open;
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
    if (!wall && !socket && material != HUSK) {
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

    // The loaded part of the city ends somewhere. From outside, darkness comes first.
    if (F.inward < 0.0) color *= 1.0 - smoothstep(4500.0, 10500.0, dist);

    float share = max(glow.r, max(glow.g, glow.b));
    share = share / (share + max(color.r, max(color.g, color.b)) + 1e-4);
    outColor = vec4(color + glow, share);
    // a: whether the air shader should add a reflection
    outNormal = vec4((polished ? N : base) * 0.5 + 0.5, polished ? 1.0 : 0.0);
}
