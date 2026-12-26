// The whole window as one triangle, and the light of the hour: every colour of the bay, between the two hours nearest.
uniform float u_hour;
uniform float u_day;
out vec2 v_uv;
flat out vec3 v_top, v_mid, v_low, v_sun, v_cloud, v_under, v_sea, v_shoal, v_wall, v_leaf, v_haze;
flat out vec4 v_amount;   // stars, windows lit, the glow around the sun, how thick the clouds look
flat out vec4 v_place;    // where the sun is, and the moon
flat out float v_moon;    // the moon's age, 0 to 1

const int N = 14;
const float AT[14] = float[14](0.0, 4.4, 5.3, 6.1, 7.4, 9.5, 13.0, 16.0, 17.4, 18.25, 19.0, 19.7, 21.0, 24.0);

vec3 c(int h) { return vec3(float((h >> 16) & 255), float((h >> 8) & 255), float(h & 255)) / 255.0; }

// top of the sky, its middle, over the water; the sunlight; clouds in the light and in the shade;
// the sea far and near; the light on the walls; the light on the palms; the haze over the city
const int COLOURS[154] = int[154](
    0x05060f, 0x0d0d28, 0x2b1d4d, 0xb9c4ff, 0x2f2a55, 0x0b0a1c, 0x0a0c20, 0x0a1024, 0x221c3c, 0x12122a, 0x2a1b49,
    0x070a1c, 0x171a40, 0x3c2a5c, 0xc6b9ff, 0x3a3364, 0x10102a, 0x0d1230, 0x0e1a38, 0x2a2548, 0x15162f, 0x35285a,
    0x18265c, 0x5a4a8e, 0xe88a86, 0xffa27c, 0xe8909a, 0x3c3468, 0x2a2f60, 0x24406a, 0x62507c, 0x2c2a48, 0xb8788e,
    0x35589e, 0xb98cb0, 0xffbe84, 0xffb066, 0xffc9a0, 0x7a6592, 0x55618e, 0x3f7f96, 0xc09a92, 0x6a5a5c, 0xf0b090,
    0x2f7ac8, 0x86b8e0, 0xffe2bd, 0xffdca0, 0xfff0dc, 0x9db0cc, 0x3f86ae, 0x4cb8bc, 0xf2dcc4, 0xd8cfae, 0xe8dccb,
    0x1f6fcc, 0x62b2ea, 0xd6eefa, 0xfff2d2, 0xffffff, 0xb4cbe0, 0x2384b4, 0x3fc6c4, 0xffffff, 0xffffff, 0xcfe4f0,
    0x1766c8, 0x57aeee, 0xcdeefc, 0xfff8e6, 0xffffff, 0xb0cbe2, 0x1c80b6, 0x3accc6, 0xffffff, 0xffffff, 0xc8e4f2,
    0x2870c4, 0x74b6e6, 0xffeccb, 0xffe6b0, 0xfff6e4, 0xa8b8d0, 0x2c7dac, 0x46b8b8, 0xfff0d8, 0xf6e6c0, 0xecdfc8,
    0x3a5aae, 0xc79ab0, 0xffc978, 0xffb050, 0xffd298, 0x94789a, 0x5a6a9a, 0x4a8a9a, 0xe0ac84, 0x907050, 0xf4bc88,
    0x2c2470, 0xd0527e, 0xff9a4e, 0xff7a3a, 0xff9466, 0x64346e, 0x6a3a72, 0x4a3a72, 0x9a5668, 0x3a2430, 0xf47a5c,
    0x190f48, 0x8a2e78, 0xff5f6c, 0xff4f5c, 0xf0508a, 0x36164a, 0x431c5a, 0x321a50, 0x4e2a52, 0x1e1226, 0xb83c78,
    0x100a30, 0x4a1c66, 0xc03a84, 0xff5a94, 0x96377e, 0x200e36, 0x240f40, 0x1c0f36, 0x331e46, 0x150d20, 0x762c6c,
    0x080718, 0x1c1240, 0x55246c, 0xc9b4ff, 0x4a2c6a, 0x120b26, 0x120c2a, 0x100d26, 0x291c40, 0x12101f, 0x44205e,
    0x05060f, 0x0d0d28, 0x2b1d4d, 0xb9c4ff, 0x2f2a55, 0x0b0a1c, 0x0a0c20, 0x0a1024, 0x221c3c, 0x12122a, 0x2a1b49);
const vec4 AMOUNTS[14] = vec4[14](
    vec4(1.00, 0.52, 0.00, 0.55), vec4(0.85, 0.36, 0.00, 0.60), vec4(0.22, 0.44, 0.35, 0.85), vec4(0.00, 0.24, 0.95, 0.95),
    vec4(0.00, 0.02, 0.70, 0.95), vec4(0.00, 0.00, 0.45, 1.00), vec4(0.00, 0.00, 0.35, 1.00), vec4(0.00, 0.00, 0.50, 1.00),
    vec4(0.00, 0.04, 0.90, 1.00), vec4(0.02, 0.34, 1.15, 1.00), vec4(0.25, 0.66, 0.70, 0.95), vec4(0.55, 0.84, 0.30, 0.80),
    vec4(0.90, 0.86, 0.00, 0.60), vec4(1.00, 0.52, 0.00, 0.55));

vec3 blend(int a, int b, float t, int which) { return mix(c(COLOURS[a * 11 + which]), c(COLOURS[b * 11 + which]), t); }

void main() {
    v_uv = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(v_uv * 2.0 - 1.0, 0.0, 1.0);
    float h = clamp(u_hour, 0.0, 23.999);
    int a = 0;
    for (int i = 0; i < N - 1; i++) if (h >= AT[i]) a = i;
    int b = a + 1;
    float t = (h - AT[a]) / (AT[b] - AT[a]);
    v_top = blend(a, b, t, 0); v_mid = blend(a, b, t, 1); v_low = blend(a, b, t, 2); v_sun = blend(a, b, t, 3);
    v_cloud = blend(a, b, t, 4); v_under = blend(a, b, t, 5); v_sea = blend(a, b, t, 6); v_shoal = blend(a, b, t, 7);
    v_wall = blend(a, b, t, 8); v_leaf = blend(a, b, t, 9); v_haze = blend(a, b, t, 10);
    v_amount = mix(AMOUNTS[a], AMOUNTS[b], t);
    // The sun comes up over the bridge and goes down beside the towers; the moon has the night.
    float s = (h - 5.95) / 12.6;
    v_place.xy = vec2(mix(-1.02, -0.560, s), 1.28 * sin(3.14159 * clamp(s, -0.1, 1.1)));
    float n = fract((h - 18.6) / 24.0) * 24.0 / 11.2;
    v_place.zw = vec2(mix(-1.02, -0.30, n), n < 1.08 ? 0.47 * pow(max(sin(3.14159 * n), 0.0), 0.55) - 0.05 : -1.0);
    v_moon = fract((u_day - 5.76) / 29.530588);
}
