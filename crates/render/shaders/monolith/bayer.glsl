// Sixteen different values in every 4x4 block of pixels, so that averaging a block is exact.
float bayer(ivec2 p) {
    int x = p.x & 3, y = p.y & 3, d = x ^ y;
    return (float(((d & 1) << 3) | ((y & 1) << 2) | (d & 2) | (y >> 1)) + 0.5) / 16.0;
}
