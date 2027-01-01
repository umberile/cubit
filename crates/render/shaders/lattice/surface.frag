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

// Fine joints between triangular tiles of a given size. Each direction is filtered by its own
// footprint, or lines that run towards the camera would blur with the ones that cross its path.
float jointsAt(vec2 p, float size, float width) {
    float sum = 0.0;
    for (int i = 0; i < 3; i++) {
        float x = dot(p, HEX[i].yx);
        float w = fwidth(x);
        float d = abs(fract(x / size + 0.5) - 0.5) * size;
        float wide = max(width, w);
        sum += (1.0 - smoothstep(wide * 0.5, wide * 1.5, d)) * width / wide * (1.0 - smoothstep(0.15, 0.5, w / size));
    }
    return sum;
}

// Light thrown onto the ground by facets overhead: a few sharp triangles, sliding too slowly to see.
float caustics(vec2 p, float pixel) {
    float sum = 0.0;
    for (int i = 0; i < 2; i++) {
        float size = i == 0 ? 0.7 : 1.3;
        vec2 q = (i == 0 ? p : p.yx) / size + F.time * 0.004;
        vec3 cell = floor(vec3(dot(q, HEX[0]), dot(q, HEX[1]), dot(q, HEX[2])));
        sum += smoothstep(0.93, 1.0, hash31(cell + 5.0 * float(i)));
    }
    return mix(sum, 0.07, smoothstep(0.1, 0.6, pixel));
}

// Around the gate, light soaks into the jasper of the outer wall: a stone "clear as crystal".
vec3 gateGlow(vec3 N, float along, float height, float across) {
    vec3 to = towardsGate(along, height, across);
    float soaked = smoothstep(90.0, 0.0, along) * exp(-length(to) / 750.0);
    float facing = sat(dot(vec3(-N.x, N.y, N.z), normalize(to + vec3(-90.0, 0.0, 0.0))));
    return vec3(0.95, 0.045, 0.030) * soaked * (0.06 + 1.5 * facing * facing);
}

// Light that falls into the depth through the gaps beside the street, from the west and from the
// middle of the nave. It soaks a little way into the dead crystal, which makes that glow like wine.
vec3 gapLight(vec3 N, vec3 albedo, float along, float height, float across) {
    vec3 from = normalize(vec3(-0.75, 0.85, -0.75 * sign(across) * smoothstep(0.0, 60.0, abs(across))));
    float facing = sat(dot(N, from) * 0.9 + 0.1);
    float reach = exp(min(height, 0.0) / 230.0) * smoothstep(60.0, -20.0, height) * insideAt(along);
    return (albedo * vec3(2.2, 2.6, 3.0) + vec3(0.80, 0.040, 0.026)) * facing * facing * reach;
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
        glow = mix(gem, vein, 0.35 + 0.65 * nv) * mix(0.6, 3.2, nv * nv) * power;
        float close = smoothstep(0.25, 0.03, pixel);
        glow *= mix(1.0, 0.16 + 0.5 * fbm(vec3(inLocal.xz * 0.8, inLocal.y * 0.11 + F.time * 0.05), pixel), close);
    } else if (material == EMBER) {
        own = 1.0;
        float beat = 0.6 + 0.4 * sin(F.time * (0.5 + seed) + seed * 40.0);
        if (seed > 0.5) beat *= step(0.35, hash21(vec2(floor(F.time * 7.0), seed * 100.0)));
        // The long ones in the walls have almost nothing left.
        glow = mix(vec3(3.2, 0.42, 0.12), vec3(1.7, 0.13, 0.04), smoothstep(30.0, 60.0, inHalf.y)) * beat;
    } else if (material == NEEDLE) {
        albedo = vec3(0.012);
        f0 = 0.10;
    } else if (shape <= OCTA && (material == QUARTZ || material == LIT || material == JASPER)) {
        // A prism, spire or octahedron: follow the ray through it, and once more after it has
        // bounced off the far side.
        bool dead = material == JASPER;
        float size = inHalf.x;
        ray = normalize(ray + 0.08 * unevenness(inLocal, seed, pixel));
        Path way = pathThrough(shape, ray);
        float thick = way.len / size;
        vec3 behind = hallInFacet(toWorld(turn, ray), gem, height, along, 0.3) + hallInFacet(toWorld(turn, way.bounced), gem, height, along, 0.3);
        float veil = veils(inLocal, ray, way.len, seed, pixel);
        if (dead) {
            // Smoky: what little light there is comes out ruby where the crystal is thin, and not at
            // all where it is thick or full of soot.
            vec3 tint = pow(vec3(0.42, 0.045, 0.03), vec3(0.35 + thick * 0.75));
            float smoke = shards(inLocal + ray * min(way.len, size) * 0.5, size * 0.8, seed, pixel);
            glow = behind * tint * mix(5.0, 2.2, power) * mix(1.3, 0.12, smoke) * mix(0.35, 1.0, insideAt(along));
            glow += vec3(1.0, 0.22, 0.14) * veil * hall(vec3(0.0, 1.0, 0.0), gem, height, along, 1.0) * 0.08;
            // No two crystals broke off at quite the same angle.
            if (shape == PRISM && abs(inLocalNormal.y) > 0.9) {
                vec2 tilt = vec2(fract(seed * 91.7), fract(seed * 57.3)) - 0.5;
                N = normalize(N + 0.9 * (turn.t * tilt.x + turn.b * tilt.y));
            }
            f0 = 0.10;
            albedo = mix(vec3(0.12, 0.014, 0.010), vec3(0.012, 0.006, 0.006), smoke);
            // Jasper as clear as crystal: around the gate the light soaks into it.
            glow += gateGlow(N, along, height, across) * (1.25 - smoke);
            // Light from above gets through thin edges, and is lost in the middle.
            glow += gapLight(N, albedo, along, height, across) * (1.15 - smoke) * (0.15 + 2.6 * exp(-thick * 1.5));
        } else {
            vec3 tint = pow(gem, vec3(0.05 + thick * (material == LIT ? 0.30 : 0.18)));
            float lit = material == LIT ? 1.3 : 0.20;
            glow = behind * tint * 0.38;
            glow += vein * livingLight(shape, way, gem, lit) * striae(inLocal + ray * way.len * 0.4, seed, pixel) * power;
            float core = nearVein(inLocal, ray, way.len, size * 0.14);
            glow += vein * mix(gem, vec3(1.0), 0.6) * core * (material == LIT ? 0.9 : 0.05) * power;
            glow += (behind + vein * 0.25 * lit * power) * tint * veil;
            albedo = vec3(0.03, 0.035, 0.04);
            if (size > 12.0 && shape == PRISM)
                glow += vein * lamps(inLocal + ray * size * 0.35, seed, pixel) * 0.8 * power;
        }
        vec3 rim = hall(reflect(-V, normalize(N + V * 0.4)), gem, height, along, 0.5) * 2.0 + vein * power * (dead ? 0.0 : 0.10);
        glow += rim * edgeLine(shape, pixel) * (dead ? mix(0.35, 1.0, insideAt(along)) : 1.0);
    } else if (material == GLOW || (material == CLEAVAGE && shape <= OCTA)) {
        // The folded walls. The crystals in front are dark and polished. Light lives behind them:
        // it wells up from the foot of every storey and comes out where the crystal is thinnest,
        // in the folds.
        float radius = inHalf.x;
        ray = normalize(ray + 0.07 * unevenness(inLocal, seed, pixel));
        Path way = pathThrough(shape, ray);
        float fold = sat(1.0 - inLocal.z / (0.866 * radius));
        fold = material == GLOW ? 1.0 : fold * fold;
        float storey = storeyAt(height);
        float cloud = fbm(vec3(along * 0.006, height * 0.0022, across * 0.006) + ray * 0.15, pixel * 0.006);
        float well = 1.5 * exp(-storey * 8.0) + 0.22 * exp(-storey * 2.5) + 0.05 * smoothstep(0.45, 0.75, cloud);
        vec3 tint = pow(gem, vec3(0.45 + 1.1 * smoothstep(0.0, 0.3, storey)));
        float grain = striae(inLocal + ray * way.len * 0.4, seed, pixel);
        glow = vein * tint * well * fold * grain * (material == GLOW ? 0.55 : 0.42) * power;
        vec3 behind = hallInFacet(toWorld(turn, way.bounced), gem, height, along, 0.25);
        glow += behind * pow(gem, vec3(0.5 + 0.5 * way.len / radius)) * 0.30;
        glow += vein * tint * veils(inLocal, ray, way.len, seed, pixel) * 0.05 * power;
        glow += vein * vec3(1.0, 0.90, 0.74) * lamps(inLocal + ray * 4.0, seed, pixel) * (material == GLOW ? 0.0 : 0.9) * power;
        vec3 rim = hall(reflect(-V, normalize(N + V * 0.4)), gem, height, along, 0.6) * 1.6 + vein * gem * (0.02 + 0.4 * well) * power;
        glow += rim * edgeLine(shape, pixel);
        albedo = vec3(0.022, 0.025, 0.03);
        f0 = 0.06;
        mirror = 0.12;
    } else if (material == QUARTZ) {
        // Shelves and bridges: milky crystal, cut in triangles where it is walked on.
        float cloud = fbm((inLocal + ray * 2.5) * 0.16 + seed * 50.0, pixel * 0.16);
        albedo = mix(vec3(0.02, 0.024, 0.03), vec3(0.08, 0.09, 0.10), cloud) * mix(vec3(1.0), gem, 0.4);
        float level = step(0.9, normalize(inLocalNormal).y);
        float joints = jointsAt(inLocal.xz, 9.25, 0.05) + 0.4 * jointsAt(inLocal.xz, 1.85, 0.012);
        // The same joints again further down, and the light below them.
        vec3 under = inLocal + ray * (2.2 / max(abs(ray.y), 0.3));
        glow = vein * gem * level * (0.10 * jointsAt(under.xz, 9.25, 0.12) + 0.05 * cloud) * power;
        glow += vein * mix(gem, vec3(1.0), 0.4) * (0.14 * joints * level + (0.03 + 0.04 * cloud) * (1.0 - level)) * power;
        glow += caustics(inLocal.xz + seed * 90.0, pixel) * vein * mix(gem, vec3(1.0), 0.5) * 0.13 * level * power;
        f0 = 0.07;
        mirror = 0.12;
    } else if (material == BISMUTH) {
        // Dark terraces around a lamp. Each step has its own film of oxide, so its own colour.
        float level = (1.0 - inLocal.z / inHalf.z) * 0.5 * HOLLOW_STEPS;
        float film = 0.46 + 0.07 * floor(level + 0.5) + 0.22 * (1.0 - nv) + 0.2 * fbm(inLocal * 0.02, pixel * 0.02);
        vec3 skin = 0.5 + 0.5 * cos(6.2832 * (film + vec3(0.0, 0.33, 0.67)));
        skin = mix(gem, skin * (0.3 + gem), 0.25) * mix(vec3(1.0), gem, 0.15 * level);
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
            glow = gateGlow(N, along, height, across) * (1.25 - cloud);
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
    color += (shape <= OCTA ? hallInFacet(reflect(-V, N), gem, height, along, mirror)
                            : hall(reflect(-V, N), gem, height, along, mirror)) * shine;
    color += gateSpill(N, along, height, across) * albedo * vec3(0.80, 0.90, 1.0);

    vec3 lamp = lampLight(V, dist);
    color += lamp * (albedo * nv + 0.25 * pow(nv, 60.0) + 0.03);

    outColor = vec4(color + glow, own);
    outNormal = vec4(N * 0.5 + 0.5, 1.0);
}
