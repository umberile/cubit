// Output helpers for air shaders.

vec3 toScreen(vec3 color) {
    // The sRGB curve, then a little dither, or long gradients band.
    color = mix(color * 12.92, 1.055 * pow(max(color, vec3(1e-6)), vec3(1.0 / 2.4)) - 0.055,
                step(0.0031308, color));
    float n = hash21(gl_FragCoord.xy) + hash21(gl_FragCoord.xy + 71.0) - 1.0;
    return color + n / 255.0;
}
