// The light there is, shared by surfaces, hands and air.

// It comes from above, through the open side of the high nave.
const vec3 SUN_COLOR = vec3(2.45, 2.26, 1.96);
// The heart of the city is in the west. This is what keeps a shadow from being a hole.
const vec3 HEART = vec3(0.70, 0.56, 0.38);
// What comes back from everywhere else.
const vec3 SKY = vec3(0.25, 0.28, 0.325);
// Mains that still carry power.
const vec3 GLOW = vec3(1.0, 0.065, 0.014);
const vec3 LAMP = vec3(1.0, 0.90, 0.74);
const vec3 GOLD = vec3(1.0, 0.70, 0.30);

// How far inside the open centre a place is. Nothing shades anything there, so there is less light, or
// it would be a white page.
float centreAt(float inward) { return smoothstep(1.0845e6, 1.0885e6, inward); }

// Light without the sun in it, for a surface that faces N. `powered` is 1 from the street upwards, and
// `lit` is how much of its light the district still has. What is left without any comes from next door.
vec3 fillOn(vec3 N, float powered, float inside, float height, float lit) {
    vec3 upper = HEART * (0.10 + 0.62 * pow(sat(0.5 - 0.5 * N.x), 1.6)) + SKY * (0.42 + 0.50 * N.y);
    // Below, what falls through the gaps beside the street spends itself on the way down.
    vec3 lower = SKY * sat(0.50 + 0.50 * N.y) * (0.30 + 0.90 * exp(min(height, 0.0) / 330.0));
    vec3 dark = SKY * (0.27 + 0.16 * N.y) + HEART * 0.07 * sat(-N.x);
    return mix(dark, mix(lower, upper, powered), lit) * mix(0.03, 1.0, inside);
}
