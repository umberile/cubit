#version 460
#include "common.glsl"
#include "lattice/crystal.glsl"

// Lines in three directions at 60 degrees, present only here and there: how crystal splits.
float seams(vec2 p, float size, float width, float pixel, float seed) {
    float sum = 0.0;
    float w = max(width, pixel);
    for (int i = 0; i < 3; i++) {
        vec2 n = HEX[i];
        float x = dot(p, n) / size;
        float row = floor(x + 0.5);
        float d = abs(x - row - (hash21(vec2(row, seed * 91.0 + float(i))) - 0.5) * 0.7) * size;
        float y = dot(p, vec2(-n.y, n.x)) / size;
        float part = hash21(vec2(floor(y * 0.5 + 0.37 * row), row + float(i) * 17.0 + seed * 53.0));
        sum += (1.0 - smoothstep(w * 0.5, w * 1.5, d)) * step(0.72, part) * (width / w);
    }
    return sum * (1.0 - smoothstep(0.08, 0.4, pixel / size));
}

// Light thrown onto the ground by facets overhead: sharp-sided patches, hardly moving.
float caustics(vec2 p, float pixel) {
    float sum = 0.0;
    vec2 q = p * 0.11;
    for (int i = 0; i < 2; i++) {
        q += 0.5 * vec2(sin(q.y * 1.3 + F.time * 0.03 + float(i) * 2.0), cos(q.x * 1.1 - F.time * 0.02));
        vec3 f = abs(fract(vec3(dot(q, HEX[0]), dot(q, HEX[1]), dot(q, HEX[2])) * (0.6 + 0.37 * float(i))) - 0.5);
        sum += smoothstep(0.035, 0.0, min(f.x, min(f.y, f.z))) + 0.4 * step(0.36, min(f.x, max(f.y, f.z)));
    }
    return sum * (1.0 - smoothstep(0.5, 3.0, pixel)) + 0.5 * smoothstep(0.5, 3.0, pixel);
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
    float across = F.across + inPos.z;
    float power = powerHere(height, along, across);
    float pixel = max(length(dFdx(inLocal)), length(dFdy(inLocal)));
    float nv = sat(dot(N, V));
    vec3 gem = gemAt(along);
    vec3 vein = veinLight(gem, along);

    Turn turn = turnHere(N);
    vec3 into = refract(-V, N, AIR_TO_CRYSTAL);
    vec3 ray = toPiece(turn, into);

    // How far out a point of a terraced hollow is: 1 at the rim. Beyond it the slab is plain wall.
    float ring = 0.0;
    if (material == BISMUTH) {
        vec2 h = abs(inLocal.xy);
        ring = max(h.x, h.x * 0.5 + h.y * 0.8660254) / (0.8660254 * inHalf.x * HOLLOW_RIM);
        if (ring > 1.001) material = CLEAVAGE;
    }

    vec3 color = vec3(0.0);
    vec3 glow = vec3(0.0);
    float own = 0.0;      // how much of the glow is a light source, and not light passing through
    vec3 albedo = vec3(0.0);
    float f0 = 0.05;
    float mirror = 0.0;   // how blurred reflections are

    if (material == VEIN) {
        own = 1.0;
        // Brightest along its middle, so that it stays a thread up close and not a white bar.
        glow = mix(gem, vein, 0.35 + 0.65 * nv) * mix(0.8, 5.0, nv * nv) * power;
        float close = smoothstep(0.25, 0.03, pixel);
        glow *= mix(1.0, 0.16 + 0.5 * fbm(vec3(inLocal.xz * 0.8, inLocal.y * 0.11 + F.time * 0.05), pixel), close);
    } else if (material == EMBER) {
        own = 1.0;
        float beat = 0.6 + 0.4 * sin(F.time * (0.5 + seed) + seed * 40.0);
        if (seed > 0.5) beat *= step(0.35, hash21(vec2(floor(F.time * 7.0), seed * 100.0)));
        glow = vec3(3.2, 0.42, 0.12) * beat;
    } else if (material == NEEDLE) {
        albedo = vec3(0.012);
        f0 = 0.10;
    } else if (shape <= OCTA && (material == QUARTZ || material == LIT || material == JASPER)) {
        // A prism, spire or octahedron: follow the ray through it, and once more after it has
        // bounced off the far side.
        bool dead = material == JASPER;
        vec3 exitFacet, secondFacet;
        float size = inHalf.x;
        ray = normalize(ray + vec3(0.0, 0.05 * growthLines(inLocal.y, seed, pixel), 0.0));
        float len = leaves(shape, inLocal, ray, exitFacet);
        vec3 away = inLocal + ray * len;
        vec3 bounced = reflect(ray, exitFacet);
        float more = leaves(shape, away - exitFacet * size * 0.01, bounced, secondFacet);

        float root = shape == SPIRE ? 1.0 - smoothstep(-0.9, 0.5, inLocal.y / inHalf.y) : 0.35;
        float thick = len / size;
        if (dead) {
            // Smoky: what little light there is comes out ruby where the crystal is thin, and not at
            // all where it is thick or full of soot.
            vec3 tint = pow(vec3(0.42, 0.045, 0.03), vec3(0.35 + thick * 0.75));
            float smoke = fbm(inLocal * vec3(1.0, 0.45, 1.0) / size + ray * 0.6 + seed * 30.0, pixel / size);
            vec3 behind = hall(toWorld(turn, ray), gem, height, along, 0.5) + hall(toWorld(turn, bounced), gem, height, along, 0.5);
            glow = behind * tint * mix(5.0, 2.2, power) * smoothstep(0.72, 0.30, smoke);
            glow += vec3(1.0, 0.22, 0.14) * veils(inLocal, ray, len, seed, pixel) * hall(vec3(0.0, 1.0, 0.0), gem, height, along, 1.0) * 0.5;
            f0 = 0.08;
            albedo = mix(vec3(0.10, 0.012, 0.009), vec3(0.014, 0.008, 0.008), smoothstep(0.40, 0.60, smoke));
        } else {
            vec3 tint = pow(gem, vec3(material == LIT ? 0.10 + thick * 0.34 : 0.06 + thick * 0.22));
            float core = nearVein(inLocal, ray, len, size * 0.10) + 0.2 * nearVein(inLocal, ray, len, size * 0.4);
            float echo = nearVein(away, bounced, more, size * 0.12);
            float lit = material == LIT ? 1.0 : 0.02 + 0.06 * seed * seed;
            lit *= mix(0.35, 1.3, root) * power;
            glow = vein * lit * (core * 1.5 * sqrt(tint) + echo * 0.5 * tint);
            glow += (hall(toWorld(turn, ray), gem, height, along, 0.3) + hall(toWorld(turn, bounced), gem, height, along, 0.3)) * tint * 0.7;
            glow += vein * tint * veils(inLocal, ray, len, seed, pixel) * (0.03 + 0.4 * lit);
            // Milk hangs inside, thickest at the root. Seen along a longer path there is more of it,
            // so facets look deep in the middle and thin at their edges.
            float milk = fbm((inLocal + ray * len * 0.45) * vec3(2.2, 0.7, 2.2) / size + seed * 60.0, pixel / size * 2.2);
            milk = smoothstep(0.30, 0.80, milk) * (1.0 - exp(-thick * 0.9)) * mix(0.25, 1.0, root);
            glow += vein * mix(vec3(1.0), gem, 0.15) * milk * (material == LIT ? 0.42 : 0.13) * power;
            albedo = vec3(0.80, 0.88, 0.95) * mix(vec3(1.0), gem, 0.2) * mix(0.05, 0.36, root * root);
            if (size > 6.0 && shape != OCTA)
                glow += vein * lamps(inLocal + ray * size * 0.35, seed, pixel) * (1.0 - smoothstep(0.5, 0.95, inLocal.y / inHalf.y)) * 0.8 * power;
        }
        float line = edgeLine(shape, pixel);
        vec3 rim = hall(reflect(-V, normalize(N + V * 0.4)), gem, height, along, 0.5) * (dead ? 2.0 : 2.2) + vein * power * (dead ? 0.0 : 0.06);
        glow += rim * line;
    } else if (material == QUARTZ) {
        // Shelves and bridges: milky crystal, cut in triangles where it is walked on.
        float cloud = fbm((inLocal + ray * 2.5) * 0.16 + seed * 50.0, pixel * 0.16);
        albedo = mix(vec3(0.16, 0.19, 0.23), vec3(0.52, 0.58, 0.64), cloud);
        vec2 at = inLocal.xz;
        float tile = 1e3, fine = 1e3;
        for (int i = 0; i < 3; i++) {
            float x = dot(at, HEX[i].yx);
            tile = min(tile, abs(fract(x / 9.25 + 0.5) - 0.5) * 9.25);
            fine = min(fine, abs(fract(x / 1.85 + 0.5) - 0.5) * 1.85);
        }
        float level = step(0.9, normalize(inLocalNormal).y);
        float lines = (1.0 - smoothstep(0.05, 0.05 + pixel * 1.5, tile)) * (1.0 - smoothstep(0.5, 3.0, pixel))
                    + 0.5 * (1.0 - smoothstep(0.012, 0.012 + pixel * 1.5, fine)) * (1.0 - smoothstep(0.1, 0.5, pixel));
        glow = vein * mix(gem, vec3(1.0), 0.4) * (0.10 * lines * level + 0.05 * cloud * cloud + 0.10 * (1.0 - level) * cloud) * power;
        glow += caustics(inLocal.xz + seed * 90.0, pixel) * vein * mix(gem, vec3(1.0), 0.6) * 0.16 * level * power;
        f0 = 0.05;
        mirror = 0.5;
    } else if (material == BISMUTH) {
        // Dark terraces around a lamp. Each step has its own film of oxide, so its own colour.
        float level = (1.0 - inLocal.z / inHalf.z) * 0.5 * HOLLOW_STEPS;
        float film = 0.46 + 0.07 * floor(level + 0.5) + 0.22 * (1.0 - nv) + 0.2 * fbm(inLocal * 0.02, pixel * 0.02);
        vec3 skin = 0.5 + 0.5 * cos(6.2832 * (film + vec3(0.0, 0.33, 0.67)));
        skin = mix(vec3(0.7), skin, 0.22) * mix(vec3(1.0), gem, 0.75);
        // Within a step there are finer ones, each a little darker or brighter than the last.
        float fine = inLocalNormal.z > 0.5 ? ring * 62.0 : level * 7.0;
        skin *= mix(0.72, 0.45 + 0.75 * hash21(vec2(floor(fine), seed * 77.0)), 1.0 - smoothstep(0.5, 2.5, pixel));
        vec3 lamp = vec3(0.0, 0.0, inHalf.z * 0.45) - inLocal;
        float d = length(lamp);
        float facing = max(dot(normalize(inLocalNormal), lamp / d), 0.0);
        glow = vein * skin * facing * 6.0 / (1.0 + pow(d / 68.0, 3.0));
        // The lip of every step catches the lamp.
        float lip = inLocalNormal.z > 0.5 ? abs(fract((1.0 - ring) * (HOLLOW_STEPS + 1.5) + 0.5) - 0.5) * inHalf.x * HOLLOW_RIM / (HOLLOW_STEPS + 1.5)
                                          : abs(fract(level + 0.5) - 0.5) * 2.0 * inHalf.z / HOLLOW_STEPS;
        float w = 0.7;
        glow += vein * mix(skin, vec3(1.0), 0.5) * (1.0 - smoothstep(w, w + max(pixel, 0.1), lip)) * min(1.0, 2.0 * w / max(pixel, 0.1)) * 1.1 * exp(-d / 95.0);
        glow *= power;
        own = 0.5;
        albedo = skin * 0.05;
        mirror = 0.6;
        f0 = 0.06;
    } else {
        // Cleavage planes, and the same of jasper: a face with something far behind it.
        bool dead = material == JASPER;
        float deep = dead ? 5.0 : 9.0;
        vec3 q = inLocal + seed * 300.0 + ray * (deep / max(abs(dot(ray, normalize(inLocalNormal))), 0.3));
        float scale = dead ? 0.008 : 0.021;
        float cloud = fbm(q * scale, pixel * scale);
        float seam = seams(q.xy, 46.0, 0.35, pixel, seed);
        if (dead) {
            albedo = mix(vec3(0.12, 0.017, 0.013), vec3(0.020, 0.009, 0.009), smoothstep(0.40, 0.62, cloud));
            albedo += vec3(0.12, 0.04, 0.03) * seam;
            // Jasper as clear as crystal: around the gate the light soaks into it.
            float soaked = smoothstep(60.0, -20.0, along) * exp(-length(towardsGate(along, height, across)) / 330.0);
            float facing = sat(dot(vec3(-N.x, N.y, N.z), normalize(towardsGate(along, height, across) + vec3(-90.0, 0.0, 0.0))));
            glow = vec3(0.62, 0.030, 0.022) * soaked * (0.25 + 1.2 * (1.0 - cloud)) * (0.06 + 1.5 * facing * facing);
        } else {
            // Every face split at its own angle, so each holds the light differently.
            float cut = hash31(floor(normalize(inLocalNormal) * 40.0 + 0.5) + floor(seed * 50.0));
            albedo = mix(vec3(0.03, 0.045, 0.065), vec3(0.20, 0.25, 0.32), 0.7 * cut * cut + 0.3 * cloud) * mix(vec3(1.0), gem, 0.6);
            glow = vein * gem * (0.10 * seam + 0.055 * cut * cut * cut + 0.018 * cloud) * power;
        }
        f0 = 0.06;
        mirror = 0.3;
    }

    float shine = fresnelAt(nv, f0);
    color += albedo * hall(N, gem, height, along, 1.0) * (1.0 - shine);
    color += hall(reflect(-V, N), gem, height, along, mirror) * shine;
    color += gateSpill(N, along, height, across) * albedo * vec3(0.80, 0.90, 1.0);

    vec3 lamp = lampLight(V, dist);
    color += lamp * (albedo * nv + 0.25 * pow(nv, 60.0) + 0.03);

    outColor = vec4(color + glow, own);
    outNormal = vec4(N * 0.5 + 0.5, 1.0);
}
