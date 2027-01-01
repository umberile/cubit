// How the districts of this hall are doing. Include after common.glsl. `inward` is in metres from the
// outer wall, and a district is eight cells of 185 m.

const float DISTRICT = 1480.0;
const vec4 PERFECT = vec4(1.0, 0.0, 1.0, 0.0);

// Light, disorder, what is left in the orb that hangs here, and how hard the city works on it.
vec4 districtAt(float inward) {
    int i = int(floor(inward / DISTRICT) - F.firstDistrict);
    return i < 0 || i >= 24 ? PERFECT : F.districts[i];
}

// The same without borders, for whatever spreads.
vec4 districtAround(float inward) {
    if (F.worn == 0.0) return PERFECT;
    float at = inward / DISTRICT - 0.5;
    float t = smoothstep(0.15, 0.85, fract(at));
    return mix(districtAt((floor(at) + 0.5) * DISTRICT), districtAt((floor(at) + 1.5) * DISTRICT), t);
}

// Lights go out one cell after the other, and hesitate before they do.
float cellLit(float cell) {
    float light = districtAt((cell + 0.5) * 185.0).x;
    if (light >= 1.0) return 1.0;
    float stays = mix(0.05, 0.95, hash21(vec2(cell, 3.0)));
    float x = light * 1.2 - 0.1;
    float unsure = 1.0 - smoothstep(0.0, 0.12, abs(x - stays));
    // Slow and uneven. Nobody should have to look at a strobe.
    x -= 0.12 * unsure * smoothstep(0.45, 0.65, noise3(vec3(F.time * 0.9, cell * 17.0, 0.5)));
    return smoothstep(stays - 0.05, stays + 0.05, x);
}

// How much of the city's light there is at a place, from 0 to 1.
float litAt(float inward) {
    if (F.worn == 0.0) return 1.0;
    float at = inward / 185.0, border = round(at);
    return mix(cellLit(border - 1.0), cellLit(border), smoothstep(-26.0, 26.0, (at - border) * 185.0));
}
