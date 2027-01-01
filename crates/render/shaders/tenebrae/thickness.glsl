// How thick the air is, metres inward and above the street. Thinner near the gate, where it leaks.
float thickness(float x, float y) {
    return mix(1.8, mix(0.10, 0.70, smoothstep(500.0, 3200.0, x)), smoothstep(-160.0, 0.0, y));
}
float lightAt(float x) { return litAt(x); }
