// What is inside the crystal, and the light it stands in. Shared by surface.frag and glass.frag.
//
// Every piece is a shape with a simple outline, so the shaders can follow a ray through it exactly:
// where it enters, which facet it meets next, how close it passes to the vein along the axis. That
// is what makes a few flat faces look like something with an inside.

layout(location = 0) centroid in vec3 inPos;
layout(location = 1) centroid in vec3 inNormal;
layout(location = 2) centroid in vec3 inLocal;
layout(location = 3) centroid in vec3 inLocalNormal;
layout(location = 4) flat in vec3 inHalf;
layout(location = 5) flat in uint inTag;

// a: how much of this light ambient occlusion must leave alone
layout(location = 0) out vec4 outColor;
layout(location = 1) out vec4 outNormal;

// Must match `Material` in crates/world/src/styles/lattice.rs.
const uint QUARTZ = 0, VEIN = 1, CLEAVAGE = 2, BISMUTH = 3, LIT = 4, JASPER = 5, EMBER = 6, STREET = 7, NEEDLE = 8;
// Must match the shapes in the same file.
const uint PRISM = 4, SPIRE = 5, OCTA = 6, CLEAR_PRISM = 11, CLEAR_SPIRE = 12, CLEAR_OCTA = 13;
// Must match crates/render/src/styles/lattice.rs.
const float SHOULDER = 0.76;
const float HOLLOW_STEPS = 7.0, HOLLOW_RIM = 0.94;

const float REGION = 2220.0;   // metres of nave that belong to one gem: twelve stadia
const float AIR_TO_CRYSTAL = 1.0 / 1.55;
const vec2 HEX[3] = vec2[3](vec2(0.8660254, 0.5), vec2(0.0, 1.0), vec2(-0.8660254, 0.5));

// What white light becomes after crossing a good thickness of the gem that rules this part of the
// nave. In the order of Revelation 21:19, from the gate inwards, but starting with the second:
// the first, jasper, is the outer wall and everything below the street.
vec3 gemAt(float along) {
    const vec3 GEMS[12] = vec3[12](
        vec3(0.14, 0.34, 0.80),   // sapphire
        vec3(0.50, 0.58, 0.80),   // chalcedony
        vec3(0.07, 0.66, 0.36),   // emerald
        vec3(0.80, 0.40, 0.26),   // sardonyx
        vec3(0.88, 0.20, 0.10),   // carnelian
        vec3(0.62, 0.74, 0.18),   // chrysolite
        vec3(0.22, 0.74, 0.74),   // beryl
        vec3(0.92, 0.58, 0.16),   // topaz
        vec3(0.34, 0.80, 0.44),   // chrysoprase
        vec3(0.92, 0.34, 0.10),   // jacinth
        vec3(0.46, 0.24, 0.84),   // amethyst
        vec3(0.80, 0.14, 0.10)    // jasper
    );
    float r = max(along, 0.0) / REGION;
    int i = int(r) % 12;
    return mix(GEMS[i], GEMS[(i + 1) % 12], smoothstep(0.9, 1.0, fract(r)));
}

// The light in the veins. It is stronger towards the heart of the city, and breathes too slowly to
// be caught doing it.
vec3 veinLight(vec3 gem, float along) {
    float breath = 0.88 + 0.12 * sin(F.time * 0.11 - along * 0.0016);
    return mix(vec3(0.90, 0.96, 1.0), gem, 0.22) * (0.8 + 1.6 * smoothstep(0.0, 9000.0, along)) * breath;
}

// Light arriving from a direction: the heart of the city to the west, and the glow of everything
// else. `soft` is 1 for diffuse light and 0 for a mirror.
vec3 hall(vec3 dir, vec3 gem, float height, float along, float soft) {
    float p = powerAt(height) * insideAt(along);
    float west = sat(-dir.x * 0.5 + 0.5);
    vec3 tint = mix(vec3(0.82, 0.91, 1.0), gem, 0.18);
    vec3 upper = tint * mix(0.006, 0.034, smoothstep(-0.9, 0.9, dir.y));
    vec3 sharp = vec3(2.4, 2.5, 2.6) * pow(west, 160.0) + vec3(0.17, 0.25, 0.36) * pow(west, 26.0) + 0.02 * west;
    upper += mix(sharp, vec3(0.22, 0.24, 0.26) * west * west * west, soft);
    // A mirror finds the lit columns and terraces: upright bars with sharp sides.
    if (soft < 0.5) {
        float around = abs(fract(dir.x * 3.1 + 0.2 * sign(dir.z)) - 0.5);
        float clear = 1.0 - 2.0 * soft;
        upper += clear * tint * 0.26 * smoothstep(0.45, 0.46, around) * smoothstep(0.95, 0.3, abs(dir.y));
        upper += clear * tint * 0.12 * smoothstep(0.46, 0.49, abs(fract(dir.y * 2.3 + dir.z * 1.33) - 0.5));
    }
    // Below the street there is only what falls through the gaps.
    vec3 lower = vec3(0.007, 0.0026, 0.0026);
    lower += vec3(0.20, 0.27, 0.40) * pow(sat(dir.y * 0.9 + 0.1), mix(7.0, 2.0, soft))
             * exp(min(height, 0.0) / 150.0) * insideAt(along);
    // The last strip of daylight, seen from the depth: the gap on either side of the street.
    lower += vec3(0.24, 0.32, 0.46) * (1.0 - soft) * smoothstep(0.80, 0.86, dir.y) * smoothstep(0.25, 0.32, abs(dir.z))
             * exp(min(height, 0.0) / 260.0) * insideAt(along);
    return mix(lower, upper, p);
}

// Turns directions between the world and the piece. The two frames are matched by the face's
// normal and one direction along it, which the derivatives give in both.
struct Turn { vec3 n, t, b, ln, lt, lb; };

Turn turnHere(vec3 N) {
    vec3 dx = dFdx(inPos), dy = dFdy(inPos);
    bool wide = dot(dx, dx) > dot(dy, dy);
    vec3 t = wide ? dx : dy;
    vec3 lt = wide ? dFdx(inLocal) : dFdy(inLocal);
    vec3 ln = normalize(inLocalNormal);
    t -= N * dot(t, N);
    lt -= ln * dot(lt, ln);
    // A face seen exactly edge-on has no direction along it; any will do for that one pixel.
    if (dot(t, t) < 1e-12 || dot(lt, lt) < 1e-12) {
        t = cross(N, abs(N.y) < 0.9 ? vec3(0, 1, 0) : vec3(1, 0, 0));
        lt = cross(ln, abs(ln.y) < 0.9 ? vec3(0, 1, 0) : vec3(1, 0, 0));
    }
    t = normalize(t);
    lt = normalize(lt);
    return Turn(N, t, cross(N, t), ln, lt, cross(ln, lt));
}

vec3 toPiece(Turn k, vec3 v) { return k.ln * dot(k.n, v) + k.lt * dot(k.t, v) + k.lb * dot(k.b, v); }
vec3 toWorld(Turn k, vec3 v) { return k.n * dot(k.ln, v) + k.t * dot(k.lt, v) + k.b * dot(k.lb, v); }

// Follows a ray from inside a piece to the facet where it would leave. Returns the distance and
// that facet's normal. The ends of a prism are ignored: it continues in its neighbour.
float leaves(uint shape, vec3 p, vec3 d, out vec3 facet) {
    float far = 1e9;
    facet = vec3(0.0, 1.0, 0.0);
    if (shape == OCTA || shape == CLEAR_OCTA) {
        for (int i = 0; i < 4; i++) {
            vec3 n = vec3(1.0, (i & 1) == 0 ? 1.0 : -1.0, (i & 2) == 0 ? 1.0 : -1.0) / inHalf;
            float dn = dot(d, n);
            float t = (sign(dn) - dot(p, n)) / (abs(dn) > 1e-7 ? dn : 1e-7);
            if (t < far && t > 0.0) { far = t; facet = n * sign(dn); }
        }
        facet = normalize(facet);
    } else {
        float apothem = inHalf.x * 0.8660254;
        for (int i = 0; i < 3; i++) {
            float dn = dot(d.xz, HEX[i]);
            float t = (sign(dn) * apothem - dot(p.xz, HEX[i])) / (abs(dn) > 1e-7 ? dn : 1e-7);
            if (t < far) { far = t; facet = vec3(HEX[i].x, 0.0, HEX[i].y) * sign(dn); }
        }
        if (shape == SPIRE || shape == CLEAR_SPIRE) {
            float steep = apothem / (inHalf.y * (1.0 - SHOULDER));
            for (int i = 0; i < 6; i++) {
                vec3 n = vec3(HEX[i % 3] * (i < 3 ? 1.0 : -1.0), steep).xzy;
                float dn = dot(d, n);
                float t = (steep * inHalf.y - dot(p, n)) / max(dn, 1e-7);
                if (dn > 1e-7 && t < far) { far = t; facet = normalize(n); }
            }
        }
    }
    return clamp(far, 0.0, 40.0 * max(inHalf.x, inHalf.z));
}

// Light gathered from the vein along a piece's axis by a ray that passes near it.
float nearVein(vec3 p, vec3 d, float len, float width) {
    float s = clamp(-dot(p.xz, d.xz) / max(dot(d.xz, d.xz), 1e-6), 0.0, len);
    vec2 q = p.xz + d.xz * s;
    float w = width * width;
    float near = w / (w + dot(q, q));
    return near * near;
}

// Flat cracks inside the crystal. Each catches the light only where it is not perfectly healed.
float veils(vec3 p, vec3 d, float len, float seed, float pixel) {
    float sum = 0.0;
    float size = inHalf.x;
    for (int i = 0; i < 2; i++) {
        float a = fract(seed * 7.31 + float(i) * 0.37);
        vec3 n = normalize(vec3(a - 0.5, 0.9 - a, 0.35 - 0.7 * float(i)));
        float y = (fract(seed * 13.7 + float(i) * 0.61) * 1.4 - 0.9) * inHalf.y;
        float dn = dot(d, n);
        float t = dot(vec3(0.0, y, 0.0) - p, n) / (abs(dn) > 1e-3 ? dn : 1e-3);
        if (t > 0.0 && t < len) {
            vec3 q = (p + d * t) / size;
            sum += smoothstep(0.42, 0.75, fbm(q * 2.6 + seed * 40.0, pixel / size * 2.6)) * 0.6;
        }
    }
    return sum;
}

// Quartz grows in steps across its length, and they never quite vanish: bands that tilt the surface
// a little. Returns how far, -1 to 1.
float growthLines(float y, float seed, float pixel) {
    return (fbm(vec3(y * 0.55, seed * 70.0, 0.0), pixel * 0.55) + fbm(vec3(y * 0.09, seed * 50.0, 5.0), pixel * 0.09) - 1.0) * 2.0;
}

// Somebody lived in here once: strings of lamps far below the surface of the larger crystals, one to
// a floor, along shafts that stop and start. They are the size of a window, which is what makes the
// rest the size it is.
float lamps(vec3 q, float seed, float pixel) {
    const float FLOOR = 4.0, SHAFT = 3.2;
    vec2 n = inLocalNormal.xz / max(length(inLocalNormal.xz), 1e-3);
    float side = dot(q.xz, vec2(-n.y, n.x)) / SHAFT, up = q.y / FLOOR;
    float shaft = floor(side);
    float salt = hash21(vec2(shaft + floor(seed * 311.0), dot(round(n * 2.0), vec2(1.0, 7.0))));
    float run = step(0.72, hash21(vec2(floor(up / 14.0 + salt * 9.0), salt * 57.0))) * step(0.4, salt);
    vec2 d = abs(vec2(fract(side), fract(up)) - 0.5) * vec2(SHAFT, FLOOR);
    float soft = max(pixel * 1.5, 0.05);
    float lamp = (1.0 - smoothstep(0.30, 0.30 + soft, d.x)) * (1.0 - smoothstep(0.8, 0.8 + soft, d.y));
    return mix(lamp, 0.10, smoothstep(0.5, 1.6, pixel)) * run;
}

// Distance to the nearest edge of the facet, in metres, for the thin bright line that gives every
// edge away.
float edgeDistance(uint shape) {
    if (shape == OCTA || shape == CLEAR_OCTA) {
        vec3 a = abs(inLocal / inHalf);
        return min(a.x, min(a.y, a.z)) * min(inHalf.x, inHalf.y);
    }
    vec2 n = inLocalNormal.xz;
    float len = length(n);
    if (len < 0.01) return inHalf.x;   // the flat end of a prism
    n /= len;
    float along = abs(dot(inLocal.xz, vec2(-n.y, n.x)));
    float radius = inHalf.x;
    float far = 1e9;
    if (shape == SPIRE || shape == CLEAR_SPIRE) {
        float tip = (inHalf.y - inLocal.y) / (inHalf.y * (1.0 - SHOULDER));
        far = abs(inLocal.y - inHalf.y * SHOULDER);
        radius *= min(tip, 1.0);
    }
    return min(far, radius * 0.5 - along);
}

float edgeLine(uint shape, float pixel) {
    float width = clamp(inHalf.x * 0.03, 0.01, 0.5);
    float d = max(edgeDistance(shape), 0.0);
    return (1.0 - smoothstep(width * 0.4, width * 0.4 + max(pixel, width * 0.6), d)) * min(1.0, width / max(pixel, 1e-4));
}

float fresnelAt(float nv, float f0) { return f0 + (1.0 - f0) * pow(1.0 - nv, 5.0); }

// The middle of the gate's opening, seen from a place: inwards, up, across.
vec3 towardsGate(float along, float height, float across) { return vec3(-along, 277.0 - height, -across); }

// Light spilling out through the gate onto the outside of the wall. The source is taken to stand
// well in front of the opening, or a flat wall would never catch any.
float gateSpill(vec3 N, float along, float height, float across) {
    vec3 to = towardsGate(along, height, across);
    float d = length(to);
    vec3 from = normalize(to + vec3(-260.0, 0.0, 0.0));
    float facing = sat(dot(vec3(-N.x, N.y, N.z), from));
    return (1.0 - insideAt(along)) * facing * (3.2 * exp(-d / 360.0) + 0.5 * exp(-d / 1300.0));
}

// How much of the city's power reaches a place. Outside, only the crystal around the gate has any.
float powerHere(float height, float along, float across) {
    float inside = insideAt(along);
    float d = length(towardsGate(along, height, across).yz);
    return mix(1.7 * exp(-max(d - 300.0, 0.0) / 260.0), powerAt(height), inside);
}

// The lamp you carry: the only warm light in the upper city.
vec3 lampLight(vec3 V, float dist) {
    float cone = smoothstep(0.80, 0.97, dot(-V, F.forward));
    return F.lamp * vec3(1.0, 0.78, 0.52) * 150.0 * cone / (dist * dist + 9.0) * smoothstep(420.0, 60.0, dist);
}
