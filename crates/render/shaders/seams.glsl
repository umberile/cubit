// The wounds on your hands, and what closes them. Include after common.glsl.

struct Seam { float away; float along; vec3 across; };

// The nearest point of a seam.
Seam seamAt(uint index, vec3 p) {
    Seam s = Seam(1.0, 0.0, vec3(1.0, 0.0, 0.0));
    for (uint i = index * SEAM_POINTS; i < index * SEAM_POINTS + SEAM_POINTS - 1; i++) {
        vec4 a = F.seams[i], b = F.seams[i + 1];
        vec3 d = b.xyz - a.xyz;
        float t = sat(dot(p - a.xyz, d) / dot(d, d));
        vec3 off = p - a.xyz - d * t;
        float away = length(off);
        if (away < s.away) s = Seam(away, mix(a.w, b.w, t), off / max(away, 1e-6));
    }
    return s;
}

// What a seam does to one place on the hand.
struct Mend { float black; float gold; float bare; float side; float fresh; };

Mend mendAt(uint mark, vec3 rest, float pixel) {
    if (mark == 0u) return Mend(0.0, 0.0, 0.0, 0.0, 0.0);
    vec2 state = F.seamState[mark - 1u];
    Seam s = seamAt(mark - 1u, rest);
    float rough = noise3(rest * 900.0) - 0.5;
    float ends = smoothstep(0.0, 0.10, s.along) * smoothstep(0.0, 0.10, state.x - s.along);
    float closed = state.x * state.y * 1.04;
    float mended = smoothstep(0.0, 0.03, closed - s.along);
    float here = step(s.along, state.x) * (0.35 + 0.65 * ends);
    // An open wound is ragged, and held by stitches. Gold has run into all of it and stands proud.
    float wide = here * mix(0.00115 + 0.0011 * rough, 0.00150 + 0.0004 * rough, mended);
    float wound = here > 0.0 ? 1.0 - smoothstep(-0.5, 0.5, (s.away - wide) / pixel) : 0.0;
    float stitch = abs(fract(s.along * 11.0) - 0.5) / 11.0 * 0.11;
    float thread = (1.0 - smoothstep(-0.5, 0.5, (stitch - 0.00032) / pixel)) * (1.0 - smoothstep(0.0034, 0.0042, s.away));
    wound = max(wound, thread * (1.0 - mended) * step(0.0, state.x - s.along) * step(0.05, s.along));
    return Mend(wound * (1.0 - mended), wound * mended, here * (1.0 - smoothstep(0.0028, 0.0052, s.away)) * (1.0 - wound),
                sat(s.away / max(wide, 1e-5)), smoothstep(0.10, 0.0, abs(closed - s.along)) * step(state.y, 0.995));
}
