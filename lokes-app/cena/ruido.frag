// The noise every other picture is made of, drawn once: r and g any number for each point, b and a how the water's
// face leans there. It joins with itself at the edges. (Whole numbers only, so that every card gets the same.)
in vec2 v_uv;
out vec4 o;

uint mixed(uint x) {
    x ^= x >> 16u; x *= 0x7feb352du; x ^= x >> 15u; x *= 0x846ca68bu; x ^= x >> 16u;
    return x;
}
float any_of(ivec2 p, int of, uint seed) {
    p = ivec2(p.x - of * (p.x / of), p.y - of * (p.y / of));
    return float(mixed(uint(p.x) + mixed(uint(p.y) + mixed(seed))) >> 8u) / 16777215.0;
}
float smooth_of(vec2 p, int of, uint seed) {
    ivec2 i = ivec2(floor(p));
    vec2 f = fract(p);
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(any_of(i, of, seed), any_of(i + ivec2(1, 0), of, seed), f.x),
               mix(any_of(i + ivec2(0, 1), of, seed), any_of(i + ivec2(1, 1), of, seed), f.x), f.y);
}
float swell(vec2 p) {
    p = fract(p);
    float s = 0.0, a = 0.5;
    int of = 6;
    for (int k = 0; k < 5; k++) {
        float n = smooth_of(p * float(of), of, uint(40 + k));
        s += a * (1.0 - abs(2.0 * n - 1.0));
        a *= 0.52;
        of *= 2;
    }
    return s;
}
void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    float e = 1.0 / 512.0;
    float h = swell(v_uv);
    vec2 lean = vec2(swell(v_uv + vec2(e, 0.0)) - h, swell(v_uv + vec2(0.0, e)) - h) * 512.0 / 24.0;
    o = vec4(any_of(at, 512, 1u), any_of(at, 512, 2u), lean * 0.5 + 0.5);
}
