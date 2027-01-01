// Surfaces of Engraving, and of Illumination where ILLUMINATED is defined.

layout(location = 0) centroid in vec3 inPos;
layout(location = 1) centroid in vec3 inNormal;
// Not `centroid`: lines need exact derivatives, and do not mind being a pixel outside the surface.
layout(location = 2) in vec3 inLocal;
layout(location = 3) centroid in vec3 inLocalNormal;
layout(location = 4) flat in vec3 inHalf;
layout(location = 5) flat in uint inTag;

// r: light, g and b: closeness to the first and second set of lines, a: share of red ink, or of gold
// where it is negative
layout(location = 0) out vec4 outColor;
layout(location = 1) out vec4 outNormal;

// Must match `Material` in crates/world/src/styles/engraving.rs.
const uint ASHLAR = 0, ROCK = 1, FIGURE = 2, FEATHER = 3, STREET = 4, JASPER = 5, IRON = 6, TIMBER = 7,
           LIGHT = 8, GILT = 9;
// Must match `shapes` in crates/render/src/styles/engraving.rs.
const uint COLUMN = 1, ARCH = 2, COLOSSUS = 4, WING = 5, ANGEL = 6, CHOIR = 7, ROSE = 8,
           STAIR = 11;

// Depth of the recesses in the walls.
const float RECESS = 78.0;
// Paving of the street.
const float SLAB = 23.125;

float stepOf(float x) { return length(vec2(dFdx(x), dFdy(x))); }

// 1 within `halfWidth` of zero, with an edge one pixel wide.
float bandAt(float x, float halfWidth, float step) {
    return 1.0 - smoothstep(-0.5, 0.5, (abs(x) - halfWidth) / step);
}

// 1 where x is past the edge.
float step01(float edge, float x, float step) { return sat((x - edge) / step + 0.5); }

// Blocks of stone in running bond. Returns how much a joint covers this pixel, and through `stone`
// a random number for each block. `size` is the height of a course.
float bond(vec2 uv, float size, float pixel, float width, out float stone, out vec2 within) {
    float row = floor(uv.y / size);
    float shift = hash21(vec2(row, 3.0)) * 0.3 + 0.5 * mod(row, 2.0);
    vec2 cell = vec2(uv.x / (size * 2.0) + shift, uv.y / size);
    stone = hash21(floor(cell) + 7.0);
    within = fract(cell);
    vec2 edge = (0.5 - abs(within - 0.5)) * vec2(size * 2.0, size) / pixel;   // pixels to a joint
    return 1.0 - smoothstep(width - 0.5, width + 0.5, min(edge.x, edge.y));
}

// The finest line spacing is a power of two of this, in metres.
const float UNIT = 185.0 / 4096.0;

// Closeness to the nearest line along `way`, and to the nearest of those that cross it. `dx` and
// `dy` are how `way` changes from pixel to pixel.
vec2 cross2(vec2 way, vec2 dx, vec2 dy) {
    const mat2 SLANT = mat2(0.62, 0.78, -0.78, 0.62);
    vec2 slanted = SLANT * way;
    vec2 steps = vec2(length(vec2(dx.y, dy.y)), length(vec2((SLANT * dx).y, (SLANT * dy).y)));
    return vec2(cut(way.y, way.x, steps.x, UNIT), cut(slanted.y, slanted.x, steps.y, UNIT));
}

#ifdef ILLUMINATED
// How bright gold leaf is. It has no colour of its own in the dark: it shows what it reflects, which
// is the heart of the city in the west, the sky and the sun. `n` is its normal, and `p` a position on
// the thing it covers, in metres.
float leaf(vec3 n, vec3 V, vec3 p, float sun, float dist) {
    // Hand-laid leaf is never quite flat.
    float fine = 1.0 - smoothstep(0.15, 0.6, dist * F.tanY * 2.0 / F.size.y / 0.8);
    vec3 cockle = vec3(noise3(p * 0.22), noise3(p * 0.22 + 31.0), noise3(p * 0.22 + 57.0)) - 0.5;
    cockle += (vec3(noise3(p * 1.3), noise3(p * 1.3 + 31.0), noise3(p * 1.3 + 57.0)) - 0.5) * 0.5 * fine;
    vec3 r = reflect(-V, normalize(n + cockle * 0.22));
    float west = sat(-r.x);
    return 0.16 + 0.34 * sat(0.5 + 0.5 * r.y) + 0.62 * west * west + 0.9 * pow(west, 24.0)
         + sun * (0.22 + 2.2 * pow(sat(dot(r, F.sun)), 28.0));
}
#endif

void main() {
    uint shape = inTag & 0xffu;
    uint material = (inTag >> 8) & 0xffu;
    float gold = 0.0;
#ifdef ILLUMINATED
    if (material == GILT || material == LIGHT || shape == ROSE || shape == WING) gold = 1.0;
#endif
    if (material == GILT) material = ASHLAR;
    float seed = float(inTag >> 16) / 65535.0;
    vec3 N = normalize(inNormal);
    // Taken here because derivatives are only defined where all neighbouring pixels compute them.
    vec3 flatN = cross(dFdx(inPos), dFdy(inPos));
    vec3 V = -normalize(inPos);
    float dist = length(inPos);
    float height = F.height + inPos.y;
    float inward = F.inward - inPos.x;

    // Lines follow the surface: level courses on walls and around everything round, upright ones
    // in reveals so that two planes never merge, and straight across floors.
    vec3 a = abs(inLocalNormal);
    vec2 uv = a.x > a.y && a.x > a.z ? inLocal.zy : (a.y > a.z ? inLocal.zx : inLocal.xy);
    // From far away a step is thinner than a pixel, so tread and riser share one unbroken pattern.
    if (shape == STAIR && a.z < 0.5) uv = vec2(inLocal.z, inLocal.x + inLocal.y);
    vec2 way = uv;
    float veilHem = 1.0;
    bool flatFace = max(a.x, max(a.y, a.z)) > 0.999;
    if (flatFace && a.x > 0.999 && shape != STAIR) way = uv.yx;
    if (material == TIMBER || material == IRON) {
        // Along the grain.
        way = inHalf.y > max(inHalf.x, inHalf.z) ? uv.yx : uv;
        if (shape == COLUMN) way = inLocal.xy;
    }
    if (shape == ARCH || shape == ROSE) {
        vec2 c = vec2(inLocal.x, inLocal.y + inHalf.y);
        way = a.z > 0.9 ? vec2(0.0, length(c)) : vec2(c.x, inLocal.z);
    }
    if (!flatFace && (material == FIGURE || shape == WING)) way.x = (inLocal.x + inLocal.z) * 0.7;
    if (shape == COLOSSUS) {
        // The cloak is cut across; the veil, and the gown where the cloak is open, along the fall
        // of the cloth. In the proportions of `giant` in crates/render/src/styles/engraving.rs.
        vec2 at = inLocal.xy / inHalf.xy * vec2(1.28, 1.0);
        float turn = abs(atan(at.x, inLocal.z / inHalf.z));
        veilHem = at.y - 0.56 + 0.10 * at.x * at.x;
        bool gown = at.y < 0.14 && inLocal.z > 0.0 && turn < 1.05 - 0.35 * smoothstep(-1.0, 0.5, at.y);
        if (gown || veilHem > 0.0) way = vec2(inLocal.y, inLocal.x);
    }
    bool folded = (shape == ANGEL && inLocal.z < -0.3 * inHalf.z) || (shape == COLOSSUS && inLocal.z < -0.5 * inHalf.z);
    if (folded) {
        // Feathers hang in a fan from above the shoulder.
        veilHem = 1.0;
        vec2 c = vec2(abs(inLocal.x), inLocal.y) - inHalf.xy * vec2(0.1, 1.3);
        way = vec2(length(c), atan(c.x, -c.y) * inHalf.y);
    }
    // Below the belt, along the folds of the gown.
    if (shape == ANGEL && !folded && inLocal.y < 0.0) way = vec2(inLocal.y, atan(inLocal.x, inLocal.z) * inHalf.x * 0.5);
    if (shape == WING) {
        // Feathers fan out from the shoulder.
        vec2 c = inLocal.xy + inHalf.xy * vec2(1.0, 1.25);
        way = vec2(length(c), atan(c.y, c.x) * 120.0);
    }

    // ---- Light ----
    float ndl = dot(N, F.sun);
    float sun = smoothstep(0.02, 0.15, ndl) * sunlit(inPos, N);
    // Walls are either lit or not. Bodies and feathers are modelled.
    bool figure = material == FIGURE || material == FEATHER;
    if (figure) sun *= sat(0.30 + 1.1 * ndl);
    // What arrives without the sun: from the heart of the city, which is always west, and a
    // little from above.
    float powered = powerAt(height);
    float ambient = 0.10 + 0.24 * sat(0.5 - 0.5 * N.x) + 0.17 * sat(0.5 + 0.5 * N.y);
    // In the underlayer what light there is sinks from above and gives out on the way down.
    ambient *= mix(0.16 + 0.55 * exp(min(height + 60.0, 0.0) / 200.0), 1.0, powered);
    float inside = smoothstep(60.0, 180.0, inward);
    ambient *= mix(0.14, 1.0, inside);
    sun *= inside;
    // The northern side catches what bounces off the street; the southern side turns away from it.
    ambient *= 1.0 + 0.45 * N.z;
    // Recesses swallow light: the deeper behind the face of the nave's walls, the blacker.
    float face = height < 1110.0 ? 277.5 : (height < 2590.0 ? 462.5 : 647.5);
    float recess = sat((abs(inPos.z + F.across) - face) / RECESS) * inside;
    ambient *= mix(1.0, figure ? 0.9 : 0.05, sqrt(recess));
    // Figures are cut out of the dark: paler than whatever stands behind them.
    if (figure) ambient = ambient * (1.25 + 0.55 * N.z) + 0.10;
    if (shape == COLOSSUS) {
        // They stand between the gate and the light: dark from the one side, bright from the other.
        // Light creeps around the edges of them.
        float edge = 1.0 - abs(N.x);
        ambient = 0.10 + 0.34 * edge * edge + 0.60 * sat(-N.x) + 0.10 * N.y + 0.08 * N.z;
        // The face is set back into the veil, in the dark.
        vec2 oval = (inLocal.xy / inHalf.xy - vec2(0.0, 0.79)) / vec2(0.27, 0.12);
        if (inLocal.z > 0.0 && inLocal.z < 0.60 * inHalf.z) ambient *= mix(0.25, 1.0, smoothstep(0.9, 1.0, length(oval)));
    }
    float light = mix(ambient, 1.0, sun * 0.94);

    // Outside there is only what leaves through the gate.
    if (inside < 1.0) {
        vec3 gate = vec3(F.inward + 90.0, 250.0 - F.height, -F.across) - inPos;
        float d = length(gate);
        float raking = sat(dot(N, gate / max(d, 1.0)) * 1.6 + 0.12);
        light += (1.0 - inside) * raking * 2.1 * exp(-d / 620.0);
    }

    // ---- Stone ----
    float pixel = max(stepOf(uv.x), stepOf(uv.y));
    float joints = 0.9 - 0.9 * smoothstep(0.4, 1.4, abs(veilHem) * inHalf.y / max(pixel, 1e-4));
    if ((material == ASHLAR || material == ROCK || material == JASPER) && flatFace) {
        bool rough = material != ASHLAR;
        // Courses come in sizes four times apart. The finest that can still be read fades in.
        float unit = 46.25;
        float level = clamp(floor(log2(unit / (pixel * 15.0)) * 0.5), 0.0, 3.0);
        float size = unit * exp2(-2.0 * level);
        float show = smoothstep(13.0, 30.0, size / pixel);
        float stone, big; vec2 within, bigWithin;
        float fine = bond(uv, size, pixel, rough ? 0.9 : 0.35, stone, within) * show;
        float coarse = bond(uv, size * 4.0, pixel, rough ? 1.1 : 0.6, big, bigWithin);
        joints = max(fine * (rough ? 1.0 : 0.6), level > 0.0 ? coarse : 0.0);
        light *= 1.0 + (stone - 0.5) * (rough ? 0.42 : 0.16) * show;
        if (rough) {
            // Dressed stones bulge: bright along the top edge, dark under the belly.
            float belly = smoothstep(0.75, 1.0, within.y) - smoothstep(0.35, 0.0, within.y);
            light *= 1.0 + 0.34 * belly * show;
        }
    }
    if (material == STREET && N.y > 0.9) {
        // Polished: it holds a long reflection of the light at the end of the nave.
        vec3 r = reflect(-V, N);
        light = mix(light * 0.8, 1.0, pow(sat(-r.x), 30.0) * 0.8);
        vec2 step = max(vec2(stepOf(inLocal.x), stepOf(inLocal.z)), 1e-6);
        vec2 edge = (0.5 - abs(fract(inLocal.xz / SLAB) - 0.5)) * SLAB / step;
        vec2 slabs = (1.0 - smoothstep(0.1, 1.1, edge)) * smoothstep(6.0, 20.0, SLAB / step);
        joints = max(slabs.x, slabs.y) * 0.8;
        // A wheel with twelve spokes is let into the stone in every bay.
        float hub = length(inLocal.xz);
        float hubStep = max(stepOf(hub), 1e-4);
        float turn = (fract(atan(inLocal.z, inLocal.x) * 12.0 / 6.2831853) - 0.5) / 12.0 * 6.2831853 * hub;
        float pixels = max(length(step), 1e-4);
        float inlay = max(bandAt(hub - 39.0, 2.6, hubStep), max(bandAt(hub - 11.0, 1.2, hubStep), bandAt(hub - 32.0, 0.5, hubStep)));
        inlay = max(inlay, bandAt(turn, 0.9, pixels) * step01(11.0, hub, hubStep) * step01(-32.0, -hub, hubStep));
#ifdef ILLUMINATED
        gold = inlay * smoothstep(4.0, 1.0, pixels);
#else
        light *= 1.0 - 0.62 * inlay * smoothstep(3.0, 0.8, pixels);
#endif
    }
    if (shape == CHOIR) {
        // Too small for hatching: pale bodies, dark wings.
        float wide = inHalf.x / 3.0 / max(pixel, 1e-4);
        float plain = inLocal.z > -0.3 * inHalf.z ? 0.86 : 0.42;
        light = mix(max(light, plain * sat(light * 2.6)), light, smoothstep(18.0, 60.0, wide));
    }
    if (material == IRON) light *= 0.62;
    if (material == TIMBER) light = light * 1.5 + 0.13;

    // The lamp you carry wipes ink off the page.
    if (F.lamp > 0.0) {
        float cone = smoothstep(0.80, 0.97, dot(-V, F.forward));
        light += 260.0 * cone * (0.25 + 0.75 * sat(dot(N, V))) / (dist * dist + 260.0) * smoothstep(420.0, 60.0, dist);
    }

    // ---- Lines ----
    // A thing with room for only a few lines gives up its own: from there on everything is cut by
    // the same long level strokes, which run on from one piece to the next.
    float size = min(inHalf.x, inHalf.y);
    if (shape == CHOIR) size = inHalf.x / 6.0;
    if (shape == ROSE) size = 12.0;
    float own = smoothstep(3.0, 7.0, size * F.size.y / (2.0 * F.tanY * dist * lineGap()));
    vec3 city = vec3(inward, height, F.across + inPos.z);
    vec2 stroke = abs(N.y) > 0.75 ? city.xz : vec2(city.x + city.z, city.y);
    way += seed * 3.0;
    vec2 ownX = dFdx(way), ownY = dFdy(way), strokeX = dFdx(stroke), strokeY = dFdy(stroke);
    vec2 lines = vec2(0.0);
    if (own > 0.0) lines = cross2(way, ownX, ownY) - (1.0 - own);
    if (own < 1.0) lines = max(lines, cross2(stroke, strokeX, strokeY) - own);
    float first = lines.x, second = lines.y;
    light = clamp(light, 0.0, 1.5) * (1.0 - joints);
    first = mix(first, 1.0, joints);

    float red = material == JASPER ? 1.0 : 0.0;
#ifdef ILLUMINATED
    vec3 sheen = N;      // the normal that gold shines by
    float edge = 1.0;    // how far one feather stands out from the next
#endif
    if (folded || shape == WING) {
        // Each feather is light along one side and dark along the other.
        vec2 tilt = normalize(inLocalNormal).xy;
        light = min(light, 1.0) * (0.70 + 0.55 * dot(tilt, vec2(0.8, 0.6)));
#ifdef ILLUMINATED
        sheen = N;
        edge = 0.34 + 1.05 * sat(dot(tilt, vec2(0.8, 0.6)) + 0.40);
#endif
        // That roundness is only painted on. The last pass must not draw a crease at every feather.
        N = dot(flatN, flatN) > 1e-12 ? normalize(flatN) * (dot(flatN, V) < 0.0 ? -1.0 : 1.0) : N;
    }
    if (material == LIGHT) {
        // A halo: bare paper from the front. From behind it would hide the giant's head, so the
        // back shows that instead, with rays around it.
        vec2 disc = vec2(inLocal.z, inLocal.x) / inHalf.xz;
        float veil = 1.0 - smoothstep(0.98, 1.02, length(vec2(disc.x / 0.62, max(disc.y + 0.22, 0.0) / 0.84)));
        float radius = length(disc);
        vec2 strokes = veil > 0.5 ? vec2(disc.y, disc.x) : vec2(radius, atan(disc.y, disc.x));
        strokes *= inHalf.x;
        light = N.x > 0.5 ? 1.5 : mix(0.95 - 0.7 * smoothstep(0.90, 0.94, radius), 0.45, veil);
        first = max(cut(strokes.y, strokes.x, stepOf(strokes.y), UNIT), 0.0);
        second = 0.0;
    }
#ifdef ILLUMINATED
    // Lines belong to figures first. Plain masonry above the street gets thinner ones, and becomes
    // somewhere to rest the eye. Below it nothing is restful.
    if (!figure && material != IRON && material != TIMBER && shape != WING) {
        first -= mix(0.0, 0.24, powered) * (1.0 - joints);
        second -= mix(0.10, 0.38, powered);
    }
    if (material == STREET) light = light * 0.72 + 0.28;
    // Wash pools and dries unevenly.
    light *= 1.0 + 0.34 * (fbm(vec3(stroke * 0.045, 0.0), max(stepOf(stroke.x), stepOf(stroke.y)) * 0.045) - 0.5);
    if (gold > 0.0) {
        float lit = leaf(sheen, V, inLocal + seed * 97.0, sun, dist) * edge * mix(0.35, 1.0, powered);
        lit *= mix(1.0, 0.45, sqrt(recess)) * inside;
        // Outside, the gate lights it.
        lit += (1.0 - inside) * min(light, 1.2);
        if (material == LIGHT) {
            // Two rings and the rays between them are pressed into the halo.
            vec2 disc = inLocal.zx / inHalf.zx;
            float r = length(disc), ray = abs(fract(atan(disc.y, disc.x) * 24.0 / 6.2831853) - 0.5);
            float ring = max(bandAt(r - 0.93, 0.008, stepOf(r)), bandAt(r - 0.60, 0.008, stepOf(r)));
            lit = lit * (1.0 - 0.45 * max(ring, step(0.6, r) * step(r, 0.93) * smoothstep(0.30, 0.10, ray))) + 0.12;
        }
        light = mix(light, lit, gold);
        red = mix(red, -1.0, gold);
    }
#endif
    outColor = vec4(light, max(first, 0.0), max(second, 0.0), red);
    outNormal = vec4(N * 0.5 + 0.5, 1.0);
}
