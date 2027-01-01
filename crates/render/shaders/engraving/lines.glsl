// The line work. A surface does not store its ink, only how light it is and how far each pixel is
// from the nearest line that could be cut there. The last pass then knows the light completely,
// with fog, shafts and occlusion, and turns darkness into line width. That way every tone in the
// picture is made by lines, and nothing is ever plain grey.

// Distance between two lines in pixels.
#ifdef REFINED
// It depends on what is drawn. Monuments stay as dense as in the original until they are very far.
// Walls open up sooner, and what you walk on is open everywhere.
const float WALL = 0.0, PATH = 1.0, MONUMENT = 2.0, SHADED = 3.0;   // SHADED: a path in shadow
float gapScale = 1.0;
void openLines(float kind, float dist) {
    bool monument = kind == MONUMENT;
    gapScale = mix(1.0, monument ? 1.25 : 1.5, smoothstep(monument ? 1100.0 : 500.0, monument ? 2600.0 : 1700.0, dist));
    if (kind == PATH) gapScale = max(gapScale, 1.7);
    if (kind == SHADED) gapScale = max(gapScale, 1.2);
}
// Lines are never closer than the eye can part on a small screen, and look the same on a large one.
float lineGap() { return clamp(F.size.y / 165.0, 5.0, 20.0) * gapScale; }
#else
// The same at every distance from the camera.
float lineGap() { return clamp(F.size.y / 165.0, 4.4, 14.0); }
#endif

vec2 hash22(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.xx + q.yz) * q.zy);
}

// Two smooth random values around zero.
vec2 hand2(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash22(i), hash22(i + vec2(1, 0)), f.x),
               mix(hash22(i + vec2(0, 1)), hash22(i + vec2(1, 1)), f.x), f.y) - 0.5;
}

// How close this pixel is to a line: 1 on its middle, 0 halfway to the next one, and below 0 where
// a line is fading out. `across` is the coordinate the lines are spaced along, `along` the one
// they follow, and `step` how much `across` changes from one pixel to the next.
//
// Spacing is chosen in octaves: each time the surface recedes to twice the distance, every second
// line has thinned away to nothing.
float cut(float across, float along, float step, float unit) {
    float gap = lineGap();
    float level = log2(max(step, 1e-7) * gap * 0.5 / unit);
    float octave = ceil(level);
    float spacing = unit * exp2(octave);
    float between = exp2(octave - level) - 1.0;   // 1: every line is full, 0: only every second

    // An unsteady hand. The wander belongs to the surface, and passes smoothly between octaves.
    vec2 at = vec2(across / 5.0, along / 34.0) / spacing;
    vec2 hand = mix(hand2(at * 0.5 + 17.0), hand2(at), between);

    float x = across / spacing + hand.x * 0.55;
    float even = abs(x - 2.0 * round(x * 0.5));
    float odd = 1.0 - even;
    float pixels = spacing / max(step, 1e-7);
    float d = min(even * pixels, odd * pixels + (1.0 - between) * gap * 0.5);
    return 1.0 - 2.0 * d / gap - hand.y * 0.26 - 0.03;
}

// The ink a line leaves, given how close it is (from `cut`) and how dark the tone should be.
float inked(float closeness, float dark) {
    float gap = lineGap();
    float halfWidth = dark * gap * 0.5;
    float d = (1.0 - closeness) * gap * 0.5;
    return clamp(min(halfWidth - d + 0.5, 2.0 * halfWidth), 0.0, 1.0);
}
