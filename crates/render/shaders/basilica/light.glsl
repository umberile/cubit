// Light arriving from a direction. The city has no sun: light comes from its centre, which is
// always west of this gate, and from every powered surface. `soft` is 1 for diffuse light and 0
// for a mirror.
vec3 lightFrom(vec3 dir, float height, float inward, float soft) {
    float p = powerAt(height) * insideAt(inward);
    float west = sat(-dir.x * 0.5 + 0.5);
    vec3 above = mix(vec3(0.74, 0.78, 0.86), vec3(1.42, 1.38, 1.30), smoothstep(-0.3, 1.0, dir.y));
    vec3 below = vec3(0.95, 0.66, 0.30);
    vec3 upper = mix(below, above, smoothstep(-0.55 - soft * 0.4, 0.15 + soft * 0.4, dir.y));
    upper *= mix(0.42, 1.0, west);
    upper += vec3(1.75, 1.42, 0.92) * pow(west, mix(14.0, 3.0, soft)) * mix(1.4, 0.6, soft);

    // Below the street there is only what falls through the gaps.
    vec3 lower = vec3(0.010, 0.0045, 0.0055);
    lower += vec3(0.62, 0.50, 0.34) * pow(sat(dir.y * 0.9 + 0.1), mix(6.0, 2.0, soft))
             * exp(min(height, 0.0) / 210.0) * insideAt(inward);
    return mix(lower, upper, p);
}
