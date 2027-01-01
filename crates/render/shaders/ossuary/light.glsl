// The light inside the body of the city. Needs common.glsl.

// Daylight of a kind: it comes down the nave through openings in the vault.
const vec3 SUNLIGHT = vec3(1.0, 0.60, 0.36) * 10.0;

// How fast each colour dies inside flesh: red goes furthest.
const vec3 FLESH = vec3(0.30, 0.95, 1.75);

// Light from a direction that has already bounced around the nave. `soft` is 1 for the average
// over half of all directions, and 0 for a mirror.
vec3 glowFrom(vec3 dir, float height, float inward, float soft) {
    float inside = insideAt(inward);
    float up = mix(smoothstep(-0.1, 1.0, dir.y), dir.y * 0.5 + 0.5, soft);
    float west = sat(-dir.x * 0.5 + 0.5);
    vec3 upper = mix(vec3(0.017, 0.0105, 0.0190), vec3(0.30, 0.190, 0.150), up * up);
    // Warm from the centre of the city, cold from the side where the gate stands open.
    upper *= mix(vec3(0.30, 0.52, 0.95), vec3(1.55, 1.45, 1.34), west);
    // The vault is the brightest thing there is, so light thins out on the way down. Above the
    // vault it has not been through anything yet.
    upper *= 0.6 + 0.9 * smoothstep(0.0, 900.0, height) + 0.7 * smoothstep(900.0, 1500.0, height);

    vec3 lower = vec3(0.0095, 0.0020, 0.0022);
    lower += vec3(0.34, 0.135, 0.075) * pow(sat(dir.y * 0.6 + 0.4), mix(6.0, 2.5, soft)) * exp(min(height, 0.0) / 230.0);
    vec3 within = mix(lower, upper, smoothstep(-160.0, 10.0, height));

    vec3 outside = mix(vec3(0.004, 0.006, 0.012), vec3(0.095, 0.110, 0.155), smoothstep(-0.6, 1.0, dir.y));
    return mix(outside, within, inside);
}

// What something polished mirrors: walls of ribs with fog between them, and over them the vault,
// guessed as glowing skin between dark bones. `blur` is 0 for a mirror.
vec3 naveIn(vec3 dir, vec3 from, vec3 otherwise, float blur) {
    float up = max(dir.y, 0.0);
    // The walls lean together as they rise; two straight lines are close enough for a reflection.
    float toWall = (268.0 - from.z * sign(dir.z)) / max(abs(dir.z), 1e-3);
    float toVault = (900.0 - from.y) / max(up + abs(dir.z) * 0.9, 1e-3);
    float t = clamp(min(toWall, toVault), 0.0, 9000.0);
    vec3 hit = vec3(from.x - dir.x * t, from.y + dir.y * t, from.z + dir.z * t);
    float soft = blur + t * 1e-4;
    float bone = smoothstep(0.80 - soft, 0.80 + soft, abs(fract(hit.x / 185.0) - 0.5) * 2.0);
    float high = smoothstep(480.0, 760.0, hit.y);
    vec3 seen = mix(vec3(0.050, 0.024, 0.020), vec3(1.5, 0.46, 0.24), high);
    seen *= 1.0 - 0.75 * bone * exp(-t / 350.0);
    vec3 haze = vec3(0.34, 0.20, 0.145) * (0.35 + 1.4 * pow(sat(-dir.x), 24.0));
    seen = mix(haze, seen, exp(-t / 1100.0));
    return mix(otherwise, seen, smoothstep(-0.05, 0.05, dir.y) * insideAt(hit.x));
}

// The same for the depth under the street: light falls in through the gaps on both sides of it.
vec3 gapsIn(vec3 dir, vec3 from, vec3 otherwise, float blur) {
    float t = -from.y / max(dir.y, 0.02);
    float across = abs(from.z + dir.z * t);
    float soft = 12.0 + blur * 60.0 + t * 0.05;
    float gap = smoothstep(50.0 - soft, 50.0 + soft, across) * smoothstep(244.0 + soft, 244.0 - soft, across);
    float bone = smoothstep(0.70, 0.95, abs(fract((from.x - dir.x * t) / 185.0) - 0.5) * 2.0);
    return otherwise + vec3(0.95, 0.42, 0.25) * gap * (1.0 - 0.8 * bone) * exp(-t / 700.0) * step(0.02, dir.y);
}
