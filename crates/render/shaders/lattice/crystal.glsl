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
const uint QUARTZ = 0, VEIN = 1, CLEAVAGE = 2, BISMUTH = 3, LIT = 4, JASPER = 5, EMBER = 6, STREET = 7, NEEDLE = 8, GLOW = 9;
// Must match the shapes in the same file.
const uint PRISM = 4, SPIRE = 5, OCTA = 6, CLEAR_PRISM = 11, CLEAR_SPIRE = 12, CLEAR_OCTA = 13;
// Must match crates/render/src/styles/lattice.rs.
const float SHOULDER = 0.76;
const float HOLLOW_STEPS = 7.0, HOLLOW_RIM = 0.94;

const float REGION = 1480.0;   // metres of nave that belong to one gem: eight stadia, or two ribs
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

// The light in the veins: white at its source, and the gem's own colour wherever it has travelled
// through crystal. It is stronger towards the heart of the city, and breathes too slowly to be
// caught doing it.
vec3 veinLight(vec3 gem, float along) {
    float breath = 0.88 + 0.12 * sin(F.time * 0.11 - along * 0.0016);
    return mix(vec3(0.95, 0.98, 1.0), gem, 0.12) * (1.25 + 0.95 * smoothstep(0.0, 9000.0, along)) * breath;
}

// How far up its storey a height is, 0 to 1. Storeys are three cells high and start again wherever
// the nave widens: see `plot` in crates/world/src/styles/lattice.rs.
float storeyAt(float height) {
    float cells = max(height, 0.0) / 185.0;
    float from = cells < 6.0 ? 0.0 : cells < 14.0 ? 6.0 : 14.0;
    return fract((cells - from) / 3.0);
}

// Light arriving from a direction: the heart of the city to the west, and the glow of everything
// else. `soft` is 1 for diffuse light and 0 for a mirror.
vec3 hall(vec3 dir, vec3 gem, float height, float along, float soft) {
    float p = powerAt(height) * insideAt(along);
    float west = sat(-dir.x * 0.5 + 0.5);
    vec3 cool = mix(vec3(0.80, 0.90, 1.0), gem, 0.30);
    vec3 upper = cool * mix(0.004, 0.030, smoothstep(-0.9, 0.9, dir.y));
    // The heart is a blade of light, as tall as the nave and much narrower.
    vec3 sharp = vec3(2.5, 2.45, 2.35) * pow(west, 160.0)
               + vec3(0.13, 0.15, 0.17) * smoothstep(0.12, 0.0, abs(dir.z)) * sat(-dir.x * 1.2) * exp(-1.5 * abs(dir.y))
               + cool * 0.10 * pow(west, 12.0);
    upper += mix(sharp, vec3(0.22, 0.225, 0.23) * west * west * west, soft);
    // Below the street there is only what falls through the gaps.
    vec3 lower = vec3(0.007, 0.0026, 0.0026);
    lower += vec3(0.30, 0.38, 0.52) * pow(sat(dir.y * 0.9 + 0.1), mix(7.0, 2.0, soft))
             * exp(min(height, 0.0) / 210.0) * insideAt(along);
    // The last strip of daylight, seen from the depth: the gap on either side of the street.
    lower += vec3(0.50, 0.62, 0.84) * (1.0 - soft) * smoothstep(0.62, 0.70, dir.y) * smoothstep(0.18, 0.24, abs(dir.z))
             * exp(min(height, 0.0) / 260.0) * insideAt(along);
    return mix(lower, upper, p);
}

// The same, as a facet finds it. Crystal looks like crystal because its surroundings have hard edges:
// lit columns with the dark between them, and the folds of the walls behind.
vec3 hallInFacet(vec3 dir, vec3 gem, float height, float along, float soft) {
    float clear = (1.0 - soft) * powerAt(height) * insideAt(along);
    float blur = 0.005 + 0.06 * soft;
    float level = smoothstep(0.95, 0.3, abs(dir.y));
    float column = abs(fract(dir.x * 2.3 + 0.2 * sign(dir.z)) - 0.5);
    float fold = abs(fract(dir.x * 9.0 + dir.z * 2.0) - 0.5);
    float beam = abs(fract(dir.y * 2.3 + dir.z * 1.33) - 0.5);
    vec3 edges = level * vec3(0.34, 0.37, 0.40) * smoothstep(0.455 - blur, 0.465 + blur, column)
               + level * gem * 0.10 * smoothstep(0.40 - blur, 0.41 + blur, fold)
               + mix(vec3(0.80, 0.90, 1.0), gem, 0.3) * 0.10 * smoothstep(0.46 - blur, 0.47 + blur, beam);
    return hall(dir, gem, height, along, soft) + clear * edges;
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

// A ray's way through a piece: to the far side, and once more after it has bounced there.
struct Path { float len; vec3 facet; vec3 away; vec3 bounced; float more; };

Path pathThrough(uint shape, vec3 ray) {
    Path w;
    vec3 last;
    w.len = leaves(shape, inLocal, ray, w.facet);
    w.away = inLocal + ray * w.len;
    w.bounced = reflect(ray, w.facet);
    w.more = leaves(shape, w.away - w.facet * inHalf.x * 0.01, w.bounced, last);
    return w;
}

// The light that lives in a piece. It enters a spire at the root, white, turns to the colour of the
// gem as it climbs, and gathers again in the point, where every facet sends it back inwards.
// A prism carries it evenly. Thicker crystal holds more of it.
vec3 livingLight(uint shape, Path way, vec3 gem, float amount) {
    bool pointed = shape == SPIRE || shape == CLEAR_SPIRE;
    float up = pointed ? sat((inLocal.y + 0.5 * (way.away.y - inLocal.y)) / inHalf.y * 0.5 + 0.5) : 0.45;
    float root = exp(-up * 5.5);
    float tip = pointed ? smoothstep(0.80, 1.0, up) : 0.0;
    float thick = 1.0 - exp(-way.len / inHalf.x * 0.8);
    vec3 deep = gem * sqrt(gem);
    vec3 colour = mix(deep, vec3(1.0), pointed ? sat(root * root * 1.1) : 0.40);
    return (colour * (pointed ? 0.05 + 1.9 * root : 0.30) + mix(gem, vec3(1.0), 0.5) * tip * 0.5) * thick * amount;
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
            sum += smoothstep(0.48, 0.72, fbm(q * 1.7 + seed * 40.0, pixel / size * 1.7)) * 0.28;
        }
    }
    return sum;
}

// The face of a crystal is never quite flat. It grew in steps across its length, and in strands along
// it, and both bend what is seen through it. Returns a small change to the ray, in the piece.
vec3 unevenness(vec3 q, float seed, float pixel) {
    vec3 across = vec3(q.xz * 0.05, seed * 70.0);
    float steps = fbm(across + vec3(q.y * 0.55, 0.0, 0.0), pixel * 0.55) + fbm(across + vec3(q.y * 0.09, 0.0, 5.0), pixel * 0.09) - 1.0;
    float strands = fbm(vec3(q.xz * 0.9, q.y * 0.015 + seed * 20.0), pixel * 0.9) - 0.5;
    return vec3(0.35 * strands, steps, -0.35 * strands);
}

// Somebody was meant to live in here: a few lit windows, a little below the surface of the larger
// crystals. They are the size of a window, which is what makes the rest the size it is.
float lamps(vec3 q, float seed, float pixel) {
    const vec2 ROOM = vec2(2.2, 4.0);
    vec2 n = inLocalNormal.xz / max(length(inLocalNormal.xz), 1e-3);
    vec2 at = vec2(dot(q.xz, vec2(-n.y, n.x)), q.y) / ROOM;
    vec2 room = floor(at);
    float salt = floor(seed * 311.0) + dot(round(n * 2.0), vec2(1.0, 7.0));
    // Whole neighbourhoods are dark, and the edges of the others are ragged.
    float crowd = smoothstep(0.55, 0.85, noise3(vec3(at / vec2(9.0, 16.0), salt)));
    vec2 d = abs(fract(at) - 0.5) * ROOM;
    float soft = max(pixel * 1.2, 0.03);
    float lamp = (1.0 - smoothstep(0.12, 0.12 + soft, d.x)) * (1.0 - smoothstep(0.5, 0.5 + soft, d.y));
    float lit = step(1.0 - 0.34 * crowd, hash31(vec3(room, salt + 3.0)));
    return mix(lamp * lit, 0.02 * crowd, smoothstep(0.4, 1.3, pixel));
}

// How dark a place inside dead crystal is, 0 to 1. It has shattered along its own planes, so the
// soot lies in flat-sided shards, large ones broken into smaller ones.
float shards(vec3 q, float size, float seed, float pixel) {
    vec3 p = q / size + seed * 37.0;
    vec3 a = vec3(dot(p.xz, HEX[0]) + p.y * 0.35, p.y * 0.6 - dot(p.xz, HEX[1]) * 0.5, dot(p.xz, HEX[2]) + p.y * 0.2);
    float large = hash31(floor(a * 1.3) + 11.0), small = hash31(floor(a * 3.9) + 3.0);
    float detail = pixel / size;
    return mix(mix(large, small, 0.45 * (1.0 - smoothstep(0.08, 0.3, detail))), 0.5, smoothstep(0.25, 0.9, detail));
}

// Fine lines along the length of a crystal, as selenite has them. Mean 1.
float striae(vec3 q, float seed, float pixel) {
    float fine = fbm(vec3(q.xz * 1.7, q.y * 0.02 + seed * 30.0), pixel * 1.7);
    float broad = fbm(vec3(q.xz * 0.3, q.y * 0.006 + seed * 50.0), pixel * 0.3);
    return max(0.0, 1.0 + 2.4 * (fine - 0.5) + 3.0 * (broad - 0.5));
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
    if (len < 0.01) {
        // The flat end of a prism.
        vec3 a = vec3(abs(dot(inLocal.xz, HEX[0])), abs(dot(inLocal.xz, HEX[1])), abs(dot(inLocal.xz, HEX[2])));
        return inHalf.x * 0.8660254 - max(a.x, max(a.y, a.z));
    }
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
    return mix(1.4 * exp(-max(d - 300.0, 0.0) / 260.0), powerAt(height), inside);
}

// The lamp you carry: the only warm light in the upper city.
vec3 lampLight(vec3 V, float dist) {
    float cone = smoothstep(0.80, 0.97, dot(-V, F.forward));
    return F.lamp * vec3(1.0, 0.78, 0.52) * 150.0 * cone / (dist * dist + 9.0) * smoothstep(420.0, 60.0, dist);
}
