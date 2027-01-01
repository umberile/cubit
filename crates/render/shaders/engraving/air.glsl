// The last pass of Engraving. REFINED is its playable version.

const vec3 PAPER = vec3(0.850, 0.765, 0.605);
const vec3 INK = vec3(0.014, 0.011, 0.010);
const vec3 RED = vec3(0.40, 0.035, 0.018);

#ifdef REFINED
const vec3 FAR_INK = vec3(0.150, 0.095, 0.052);   // thinned with distance, but still brown ink

// Gold leaf laid on the sheet before it is printed: the lines run over it.
vec3 goldLeaf(float light, float shine) {
    vec3 c = mix(vec3(0.44, 0.235, 0.045), vec3(0.72, 0.45, 0.11), smoothstep(0.1, 0.8, light));
    return c + vec3(0.30, 0.26, 0.16) * shine;
}
#endif

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 surface = texelFetch(colorTex, at, 0);
    float depth = depthAt(at);
    vec2 s = inUv * 2.0 - 1.0;
    vec3 ray = F.forward + F.right * s.x * F.tanX - F.up * s.y * F.tanY;
    vec3 dir = normalize(ray);
    float dist = depth > 0.0 ? F.near / depth * length(ray) : 1e9;
    float pixelAngle = 2.0 * F.tanY / F.size.y;

    bool outside = F.inward < 0.0;
    Heart h = heartAt(dir, outside);
    float away = h.away, around = h.around, ray1 = h.ray, heart = h.glow;

    bool sky = depth <= 0.0;
    bool hand = depth > F.near / HAND_REACH;
    float end = F.height + dir.y * min(dist, 9000.0);
    float powered = powerAt(min(end, F.height * 0.35 + end * 0.65));
    float airLight = mix(mix(0.22, 0.74, smoothstep(-1400.0, -100.0, end)), 0.86 + 0.5 * heart, powered);
    // Nothing is out there: a ray that leaves through the gate, or starts outside, meets the void.
    bool gone = outside;
    if (!outside && dir.x > 1e-4) gone = F.height + dir.y * F.inward / dir.x < 560.0 && dist * dir.x > F.inward;

    float rays = cut(around / 6.2831853, away * 0.2, pixelAngle / max(sin(away), 1e-3) / 6.2831853, 1.0 / 8192.0);
    float veil = 0.0;   // how much of the picture here is air and not surface

    float light = surface.r, first = surface.g, second = surface.b;
#ifdef REFINED
    float kind = sky ? MONUMENT : round(texelFetch(normalTex, at, 0).a * 3.0);
    openLines(kind, sky ? 0.0 : dist);
    // Metres of air you can see through, below and above. It begins later than in the original, so
    // that what is near keeps its blacks, and then closes faster.
    const vec2 CLEAR = vec2(1000.0, 1700.0);
    const float CLOSES = 2.0;
#else
    const vec2 CLEAR = vec2(1100.0, 2400.0);
    const float CLOSES = 1.5;
#endif
    if (sky) {
        light = airLight;
        if (gone) {
            light = 0.03;
            float up = asin(clamp(dir.y, -1.0, 1.0));
            first = cut(up, atan(dir.z, dir.x), pixelAngle, 1.0 / 4096.0);
        } else {
            veil = 1.0;
        }
    } else {
#ifdef REFINED
        float far = smoothstep(700.0, 1800.0, dist) * (kind == MONUMENT ? 0.5 : 1.0);
        if (far > 0.0 && !gone) light = mix(light, lightAround(at, depth, light), far);
#endif
        if (!hand) light *= mix(1.0, occlusionAt(at, depth), 0.85);
        float fade = gone ? 1.0 : exp(-pow(dist / mix(CLEAR.x, CLEAR.y, powered), CLOSES));
        light = mix(airLight, light, fade);
        veil = (1.0 - fade) * powered;
        light += heart * (1.0 - exp(-dist / 1500.0)) * 0.8 * powered;
    }
    // The heart burns out everything far away in front of it.
    float glare = smoothstep(0.50, 0.95, exp(-away * 3.4)) * smoothstep(900.0, 3500.0, dist);
    if (outside) {
        light += exp(-away * 4.0) * (0.42 + 0.9 * ray1);
        // Through the gate there is nothing but light.
        float beyond = dist + F.inward / max(-dir.x, 1e-3);
        glare = smoothstep(0.66, 0.92, exp(-away * 4.0));
        if (!sky && dir.x < 0.0) glare = max(glare, smoothstep(60.0, 700.0, beyond));
        light += glare;
    }
    if (!gone && !hand) light += beams(dir, dist) * 0.55;

    // ---- Contours ----
    Outline o = outlineAt(at, depth, dir, light);
    float contour = o.contour, reach = o.reach, hidden = o.hidden;
    contour *= exp(-reach / 4200.0) * (1.0 - glare);
    if (outside) contour *= smoothstep(1.3, 0.9, light);
    // Where a near thing crosses a dark one, a sliver of paper keeps them apart.
    float halo = smoothstep(1.12, 1.5, hidden / max(depth, 1e-9)) * (1.0 - contour) * exp(-reach / 2500.0);

    // Engravers work in few tones: lights are left bare, and darks are closed up.
    // A brighter picture opens its darks. Bare paper cannot get any lighter.
    light = pow(clamp(light, 0.0, 1.0), (1.0 - F.closed) / max(F.exposure, 1e-3)) * (1.0 - F.closed);
    light = mix(light, light * light * (3.0 - 2.0 * light), 0.7);
    float dark = 1.0 - light;
    dark *= 1.0 - 0.9 * halo;
    float one = inked(first, dark * (0.86 + 0.16 * dark));
    float two = inked(second, clamp((dark - 0.42) * 1.6, 0.0, 0.84));
#ifdef REFINED
    // How fast the picture slides past here. A line that moves further than the gap to the next one
    // between two frames can only flicker, so then part of the ink spreads out between the lines.
    vec3 slide = F.velocity - dir * dot(F.velocity, dir);
    float speed = length(cross(F.turn, dir) + slide / dist);
    float spread = hand ? 0.0 : 0.6 * smoothstep(0.4, 1.3, speed);
    one = mix(one, dark * (0.86 + 0.16 * dark), spread);
    two = mix(two, sky ? 0.0 : clamp((dark - 0.42) * 1.6, 0.0, 0.84) * smoothstep(-0.2, 0.2, second), spread);
    gapScale = 1.0;
#endif
    float three = inked(rays, 0.34 * veil * smoothstep(0.03, 0.30, away) * (1.0 + ray1 * 1.4) * (outside ? 0.0 : 1.0));
    float ink = 1.0 - (1.0 - one) * (1.0 - two) * (1.0 - three) * (1.0 - contour);

    // Closing your eyes, the lines swell until no paper is left between them.
    ink = mix(ink, 1.0, smoothstep(0.7, 1.0, F.closed));

    // Paper: a little uneven, darker towards the edges of the sheet.
    float grain = hash21(gl_FragCoord.xy) - 0.5;
    float fibre = noise3(vec3(gl_FragCoord.xy * vec2(0.35, 0.11), 0.0)) - 0.5;
    vec3 paper = PAPER * (1.0 + 0.05 * fibre + 0.03 * grain) * (1.0 - 0.16 * pow(dot(s, s) * 0.5, 1.6));
    vec3 pigment = mix(INK, RED, sat(surface.a) * (sky ? 0.0 : 1.0) * (1.0 - contour));
#ifdef REFINED
    // There is no air in the void to thin it.
    pigment = mix(pigment, FAR_INK, sky || gone ? 0.0 : 0.75 * smoothstep(700.0, 2600.0, dist));
    float gold = sky || gone && !outside ? 0.0 : sat(-surface.a);
    if (gold > 0.0) {
        // It catches the light at the heart of the city as you move.
        vec3 r = reflect(dir, normalAt(at));
        float shine = pow(sat(-r.x), 12.0) + 0.5 * pow(sat(dot(r, F.sun)), 10.0);
        paper = mix(paper, goldLeaf(surface.r, shine), gold);
        paper = mix(paper, vec3(1.0, 0.64, 0.17), 0.40 * gold);
        ink *= 1.0 - 0.45 * gold;
    }
    // Gold glows a little: the parchment beside it turns warm, and so does the ink, as if lit from
    // behind. Parchment is nearly as bright as the screen can be, so it is tinted more than lit.
    float glow = (1.0 - exp(-1.7 * textureLod(bloomTex, inUv, 0.0).r)) * (1.0 - gold) * (1.0 - F.closed);
    paper = mix(paper, vec3(1.0, 0.68, 0.22), 0.50 * glow);
    pigment += vec3(0.34, 0.17, 0.025) * glow;
#endif
    // Shut, they see nothing at all, not even gold or what is pale with distance.
    float shut = smoothstep(0.85, 1.0, F.closed);
    pigment = mix(pigment, INK, shut);
    paper = mix(paper, INK, shut);
    outColor = vec4(toScreen(mix(paper, pigment, ink * 0.985)), 1.0);
}
