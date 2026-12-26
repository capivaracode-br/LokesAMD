// The bay, lit by its hour. A point is (x, y): x from the window's right edge, y up from the water, in windows' heights.
in vec2 v_uv;
flat in vec3 v_top, v_mid, v_low, v_sun, v_cloud, v_under, v_sea, v_shoal, v_wall, v_leaf, v_haze;
flat in vec4 v_amount;
flat in vec4 v_place;
flat in float v_moon;
out vec4 o;

uniform vec2 u_px;
uniform float u_t;
uniform float u_day;
uniform vec2 u_lean;
uniform float u_up;       // 0: the bay; 1: the eyes on the sky over it
uniform sampler2D u_noise, u_city, u_lights, u_palms, u_shapes;

const float WATER = 0.385;                 // the water's edge, from the window's foot
const float EYE_X = -0.72, FAR = 1.12;     // where the eye looks, and how long its lens is
const vec4 CITY = vec4(-2.20, 0.0, 2.30, 0.4025);   // the skyline's picture: its corner and size
const float DECK = 0.0405;                 // the bridge's road

vec3 screen(vec3 a, vec3 b) { return 1.0 - (1.0 - a) * (1.0 - min(b, 1.0)); }
float hash(float n) { return textureLod(u_noise, vec2(n * 0.0137 + 0.003, n * 0.0713 + 0.11), 0.0).r; }

float noise(vec2 p) {
    vec2 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return textureLod(u_noise, (i + f + 0.5) / 512.0, 0.0).r;
}
const mat2 TURN = mat2(0.80, 0.60, -0.60, 0.80);
float fbm(vec2 p) {
    float s = 0.0, a = 0.5;
    for (int i = 0; i < 5; i++) { s += a * noise(p); p = TURN * p * 2.03 + 17.3; a *= 0.5; }
    return s;
}
float fbm3(vec2 p) {
    float s = 0.0, a = 0.5;
    for (int i = 0; i < 3; i++) { s += a * noise(p); p = TURN * p * 2.03 + 17.3; a *= 0.5; }
    return s;
}

vec3 ray(vec2 p) { return normalize(vec3(p.x - EYE_X, p.y, FAR)); }

// The sky at p, its clouds, the sun, the moon and the stars. `calm`: 1 on the way to the eye, less on the water.
vec3 sky(vec2 p, float calm) {
    float y = max(p.y, 0.0);
    vec3 col = mix(v_low, v_mid, smoothstep(0.0, 0.30, y));
    col = mix(col, v_top, smoothstep(0.18, 0.95, y));
    vec2 sun = v_place.xy, moon = v_place.zw;
    vec2 to = p - sun;
    float far = length(to * vec2(0.82, 1.0));
    float day = smoothstep(-0.12, 0.02, sun.y);
    float glow = v_amount.z * day;
    // Around the sun, and along the water under it.
    col = screen(col, v_sun * (0.55 * exp(-far * 5.2) + 0.28 * exp(-far * 1.9)) * glow);
    col = screen(col, v_sun * 0.30 * glow * exp(-abs(p.x - sun.x) * 1.5) * exp(-y * 9.0));
    // The light of the city on the air over it, at night.
    float dome = smoothstep(0.15, 0.85, v_amount.y) * smoothstep(0.0, 0.6, v_amount.x);
    col = screen(col, dome * (vec3(0.52, 0.16, 0.44) * exp(-y * 5.2) * (0.30 + 0.70 * exp(-abs(p.x + 0.28) * 1.7)) + vec3(0.12, 0.05, 0.22) * exp(-y * 1.6)));
    // Stars, a few of them brighter; they come and go a little.
    if (v_amount.x > 0.01 && calm > 0.5) {
        vec2 g = p * 92.0;
        vec2 id = floor(g);
        vec2 r = textureLod(u_noise, (id + 0.5) / 512.0, 0.0).rg;
        vec2 at = fract(g) - 0.5 - (vec2(fract(r.x * 57.0), fract(r.y * 91.0)) - 0.5) * 0.7;
        float big = step(0.985, r.x) + 0.35 * step(0.93, r.x);
        float s = big * smoothstep(0.26, 0.0, length(at)) * (0.72 + 0.28 * sin(u_t * (1.0 + 3.0 * r.y) + r.y * 40.0));
        col += s * v_amount.x * smoothstep(0.04, 0.45, y) * mix(vec3(1.0, 0.86, 0.80), vec3(0.80, 0.88, 1.0), fract(r.y * 13.0));
    }
    // The moon, as old as it is tonight.
    float lunar = v_amount.x * (1.0 - u_up);
    if (lunar > 0.01 && moon.y > -0.2) {
        vec2 m = (p - moon) / 0.036;
        float r = length(m);
        col = screen(col, vec3(0.55, 0.60, 0.95) * lunar * (0.30 * exp(-r * 0.55) + 0.12 * exp(-r * 0.12)) * (0.35 + 0.65 * sin(3.14159 * v_moon)));
        if (r < 1.05) {
            float z = sqrt(max(1.0 - r * r, 0.0));
            float a = v_moon * 6.28318;
            float lit = smoothstep(-0.06, 0.16, dot(vec3(m.x, m.y, z), vec3(-sin(a), 0.12, -cos(a))));
            float seas = 0.80 + 0.30 * fbm3(m * 2.1 + 40.0);
            vec3 face = mix(vec3(0.10, 0.10, 0.19), vec3(1.0, 0.97, 0.90) * seas, lit);
            col = mix(col, face, smoothstep(1.03, 0.97, r) * mix(0.55, 1.0, lit) * lunar);
        }
    }
    // The sun itself: larger as it comes down.
    float low = 1.0 - smoothstep(0.0, 0.55, sun.y);
    float radius = mix(0.040, 0.088, low);
    float disc = smoothstep(radius + 0.0022, radius - 0.0022, length(to)) * day * (1.0 - u_up);
    vec3 face = mix(vec3(1.0, 0.99, 0.94), mix(v_sun, vec3(1.0, 0.93, 0.66), clamp(to.y / radius * 0.5 + 0.62, 0.0, 1.0)), low);
    col = mix(col, face, disc);

    // High clouds: a ceiling seen from under it, other every day.
    vec3 d = ray(p);
    float seed = mod(u_day, 97.0) * 7.31;
    vec2 q = d.xz / (d.y + 0.085) * vec2(0.62, 0.95) + vec2(u_t * 0.006 + seed, seed * 0.7);
    vec2 bend = vec2(fbm3(q * 0.9), fbm3(q * 0.9 + 9.7));
    float n = fbm(q * 1.35 + bend * 1.5);
    float cover = 0.47 + 0.06 * sin(seed);
    float thick = smoothstep(cover, cover + 0.26, n);
    vec2 to_sun = normalize(vec2(sun.x - p.x, 0.35)) * 0.16;
    float light = clamp(0.52 + (n - fbm3((q + to_sun) * 1.35 + bend * 1.5) * 1.06) * 3.0, 0.0, 1.0);
    vec3 cl = mix(v_under, v_cloud, light);
    cl = screen(cl, v_sun * glow * 0.75 * exp(-far * 2.6) * (0.35 + 0.65 * light));
    float over = thick * v_amount.w * smoothstep(0.015, 0.17, y) * 0.86;
    col = mix(col, cl, over);

    // Heaped clouds far over the sea, flat at their foot.
    vec2 h = vec2(p.x * 3.1 + u_t * 0.0022 + seed * 1.7, y * 5.6);
    float tall = fbm3(vec2(h.x * 0.55, 3.0 + seed)) * 1.45 - 0.42;
    float heap = fbm(h * vec2(1.25, 1.35) + vec2(0.0, 5.0)) * 1.22 + 0.10 - y * mix(8.0, 3.6, clamp(tall, 0.0, 1.0)) - (0.62 - tall * 0.55);
    float body = smoothstep(0.0, 0.10, heap) * smoothstep(0.010, 0.030, y);
    if (body > 0.0) {
        vec2 s = normalize(vec2(sun.x - p.x, sun.y - p.y + 0.10)) * vec2(0.17, 0.30);
        float toward = fbm((h + s) * vec2(1.25, 1.35) + vec2(0.0, 5.0)) * 1.22 + 0.10 - (y + s.y / 5.6) * mix(8.0, 3.6, clamp(tall, 0.0, 1.0)) - (0.62 - tall * 0.55);
        float l = clamp(0.40 + (heap - toward) * 2.5, 0.0, 1.0);
        vec3 k = mix(mix(v_under, v_low, 0.22), v_cloud, l);
        k = screen(k, v_sun * glow * 0.9 * exp(-far * 3.4) * smoothstep(0.55, 0.0, heap));
        col = mix(col, mix(k, v_low, 0.55 * exp(-y * 16.0)), body * 0.93 * v_amount.w);
    }
    return col;
}

// What a lit window looks like: warm, white, or one of the two neons.
vec3 lamp(float hue) {
    vec3 c = mix(vec3(1.0, 0.58, 0.26), vec3(1.0, 0.82, 0.55), smoothstep(0.0, 0.45, hue));
    c = mix(c, vec3(0.78, 0.90, 1.0), smoothstep(0.50, 0.78, hue));
    c = mix(c, vec3(1.0, 0.22, 0.62), smoothstep(0.80, 0.82, hue));
    return mix(c, vec3(0.16, 0.92, 1.0), smoothstep(0.88, 0.91, hue));
}

// The skyline at p, over `behind`. `soft`: how blurred it is seen (0 to the eye).
vec3 city(vec2 p, vec3 behind, float soft) {
    vec2 uv = vec2((p.x - CITY.x) / CITY.z, 1.0 - p.y / CITY.w);
    if (uv.y < 0.0 || uv.y > 1.0) return behind;
    vec4 c = textureLod(u_city, uv, soft);
    vec3 l = textureLod(u_lights, uv, soft).rgb;
    float lit = v_amount.y;
    // Concrete, or glass with the sky in it.
    vec3 skin = mix(vec3(0.93, 0.86, 0.78), vec3(0.70, 0.79, 0.88), smoothstep(0.35, 0.65, fract(c.g * 6.7)));
    vec3 wall = skin * v_wall * (0.30 + 0.72 * c.g);
    wall = mix(wall, mix(v_mid, v_top, 0.4) * 0.75, c.a * 0.55 * (1.0 - lit));
    float sun = exp(-abs(p.x - v_place.x) * 3.2) * v_amount.z * smoothstep(-0.12, 0.05, v_place.y);
    vec3 air = screen(v_haze, v_sun * sun * 0.45);
    float haze = (1.0 - c.b) * 0.86 + 0.10 * exp(-p.y * 26.0);
    vec3 col = mix(wall, air, clamp(haze, 0.0, 0.94));
    // Each window has its hour.
    float on = smoothstep(0.02, -0.02, l.r - lit - 0.02 * sin(u_t * 0.07 + l.r * 90.0)) * step(0.01, lit);
    vec3 shine = lamp(l.g) * c.a * on * (0.55 + 0.45 * c.b) * smoothstep(0.0, 0.18, lit);
    col = screen(col, shine * (1.35 + soft * 0.9));
    float night = smoothstep(0.10, 0.60, lit);
    float blink = smoothstep(0.55, 1.0, sin(u_t * 2.4 + p.x * 23.0));
    col = screen(col, vec3(1.0, 0.10, 0.16) * l.b * blink * night);
    vec3 back = mix(behind, col, c.r);
    // The light they throw around.
    float halo = textureLod(u_city, uv, 4.6 + soft * 0.4).a * 0.62 + textureLod(u_city, uv, 6.2).a * 0.55;
    back = screen(back, mix(vec3(1.0, 0.50, 0.36), vec3(0.95, 0.30, 0.72), 0.42) * halo * night * 1.25);
    back = screen(back, vec3(1.0, 0.08, 0.14) * textureLod(u_lights, uv, 4.0).b * blink * night * 2.2);
    return back;
}

// Cars on the bridge at night: white ones come, red ones go.
vec3 cars(vec2 p, float wide) {
    if (p.x < -1.72 || p.x > -0.60) return vec3(0.0);
    vec3 sum = vec3(0.0);
    for (int k = 0; k < 2; k++) {
        float way = k == 0 ? 1.0 : -1.0, step_x = 0.046;
        float x = p.x / step_x + way * u_t * 0.16 + float(k) * 0.37;
        float id = floor(x);
        float there = step(0.42, hash(id + float(k) * 61.0));
        float dx = (fract(x) - 0.5 - (hash(id + 7.0) - 0.5) * 0.6) * step_x;
        float dy = p.y - DECK - 0.0012 - float(k) * 0.0016;
        float r = length(vec2(dx, dy / wide));
        sum += there * (k == 0 ? vec3(1.0, 0.93, 0.78) : vec3(1.0, 0.13, 0.16)) * (smoothstep(0.0021, 0.0007, r) + 0.30 * exp(-r * 330.0));
    }
    return sum * smoothstep(0.20, 0.55, v_amount.y) * smoothstep(-0.60, -0.63, p.x) * smoothstep(-1.72, -1.69, p.x);
}

float side(vec2 p, vec2 a, vec2 b) { vec2 e = b - a; return ((p.x - a.x) * e.y - (p.y - a.y) * e.x) / length(e); }
float tri(vec2 p, vec2 a, vec2 b, vec2 c) { return max(max(side(p, a, b), side(p, b, c)), side(p, c, a)); }

// A sailing boat whose waterline is at `at`: colour, and how much of the point it fills.
vec4 boat(vec2 p, vec2 at, float size, float way, float edge) {
    vec2 q = (p - at) / size;
    q.x *= way;
    q = mat2(cos(0.05), sin(0.05), -sin(0.05), cos(0.05)) * q;
    if (abs(q.x) > 1.2 || q.y < -0.1 || q.y > 2.0) return vec4(0.0);
    float e = edge / size;
    float hull = max(max(q.y - 0.16 - 0.05 * q.x, -q.y), max(q.x - 0.62 - q.y * 0.9, -q.x - 0.56));
    float main_sail = tri(q, vec2(-0.05, 0.27), vec2(-0.05, 1.75), vec2(-0.62, 0.30));
    float jib = tri(q, vec2(0.02, 1.52), vec2(0.02, 0.26), vec2(0.66, 0.26));
    float cloth = min(main_sail, jib);
    vec3 col = mix(v_wall * 0.95 + 0.04, v_sun, 0.30) * (0.80 + 0.20 * step(q.x, 0.0));
    float a = smoothstep(e, -e, cloth) * 0.97;
    float h = smoothstep(e, -e, hull);
    col = mix(col, v_wall * vec3(0.55, 0.42, 0.40), h);
    float m = smoothstep(e * 1.4, 0.0, abs(q.x + 0.015) - 0.008) * step(0.1, q.y) * step(q.y, 1.82);
    return vec4(mix(col, v_wall * 0.4, m * (1.0 - h) * (1.0 - a)), max(max(a, h), m));
}

// Birds, seven of them, over the bay for a while and then gone.
float birds(vec2 p) {
    float turn = u_t / 95.0, id = floor(turn), k = fract(turn);
    vec2 lead = vec2(mix(-2.0, 0.25, k), 0.20 + 0.16 * hash(id + 3.0) + 0.02 * sin(k * 20.0));
    vec2 q = p - lead;
    if (abs(q.x + 0.05) > 0.14 || abs(q.y) > 0.09) return 0.0;
    float a = 0.0;
    for (int i = 0; i < 7; i++) {
        float f = float(i);
        vec2 at = vec2(-0.017 * abs(f - 3.0) - 0.006 * hash(f + 20.0), 0.0125 * (f - 3.0) + 0.006 * hash(f + 30.0));
        vec2 b = (q - at) / (0.0085 + 0.002 * hash(f));
        float flap = sin(u_t * (6.2 + hash(f + 9.0)) + f * 1.7);
        float x = abs(b.x);
        float wing = (0.55 * flap + 0.10) * x - 0.55 * x * x * (0.6 + 0.4 * flap);
        a = max(a, smoothstep(0.24, 0.05, abs(b.y - wing) + 0.10 * x) * smoothstep(1.05, 0.85, x));
    }
    return a;
}

// The palms: `box` where they stand (left, foot, width, height), `cut` which part of the picture they are.
vec4 palms(vec2 p, vec4 box, vec4 cut, float phase, float gust) {
    vec2 uv = (p - box.xy) / box.zw;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) return vec4(0.0);
    // The higher, the more the wind moves them, and the leaves more than the trunks.
    float up = uv.y * uv.y;
    float w = sin(u_t * 0.62 + phase) * 0.6 + sin(u_t * 1.07 + phase * 2.3 + uv.x * 2.0) * 0.4;
    float leaf = noise(uv * vec2(9.0, 7.0) + vec2(u_t * 0.55, phase)) - 0.5;
    uv.x -= (w * 0.0085 + 0.004) * up * gust;
    uv.y -= leaf * 0.0125 * smoothstep(0.45, 0.8, uv.y) * gust;
    uv.x += (noise(uv * vec2(11.0, 13.0) + vec2(u_t * 0.8, 4.0 + phase)) - 0.5) * 0.010 * smoothstep(0.45, 0.8, uv.y) * gust;
    if (uv.x < 0.004 || uv.x > 0.996) return vec4(0.0);
    vec2 at = vec2(cut.x + uv.x * cut.z, 1.0 - (cut.y + uv.y * cut.w));
    float a = texture(u_shapes, at).r;
    if (a < 0.004) return vec4(0.0);
    vec3 day = texture(u_palms, at).rgb;
    vec2 to = normalize(vec2(v_place.x - p.x, max(v_place.y, 0.05) + 0.08));
    float rim = clamp(a - texture(u_shapes, at + vec2(to.x, -to.y) * 0.0030).r, 0.0, 1.0);
    float back = exp(-length(p - v_place.xy) * 2.2) * v_amount.z;
    vec3 col = day * v_leaf * 1.12;
    col = screen(col, v_sun * rim * (0.10 + 0.85 * back));
    // At night the city lights their side.
    col = screen(col, vec3(0.80, 0.26, 0.62) * rim * 0.16 * smoothstep(0.3, 0.8, v_amount.y));
    return vec4(col, a);
}

void main() {
    float aspect = u_px.x / u_px.y;
    vec2 p = vec2((v_uv.x - 1.0) * aspect, v_uv.y - WATER + u_up * 0.50);
    vec2 back = p + u_lean * vec2(0.004, 0.003);
    vec2 town = p + u_lean * vec2(0.009, 0.004);
    float px = 1.0 / u_px.y;
    vec3 col;
    if (p.y >= 0.0) {
        col = sky(back, 1.0);
        if (p.y < CITY.w) {
            col = city(town, col, max(0.0, log2(1113.0 * px) - 0.4));
            col = screen(col, cars(town, 1.0));
        }
    } else {
        // The water. Each point of it leans, and shows what is up there where it leans to.
        float d = -p.y;
        vec3 v = normalize(vec3(p.x - EYE_X, p.y, FAR));
        vec2 w = vec2(p.x - EYE_X, FAR) / d * 0.115;
        float t = u_t;
        vec2 s = vec2(0.0);
        s += (texture(u_noise, w * vec2(0.37, 0.52) + vec2(0.010, -0.014) * t).ba - 0.5) * 1.10;
        s += (texture(u_noise, TURN * w * 0.93 + vec2(-0.016, 0.011) * t).ba - 0.5) * 0.85;
        s += (texture(u_noise, w * vec2(2.3, 2.9) + vec2(0.022, 0.031) * t).ba - 0.5) * 0.55;
        s *= mix(0.050, 0.150, smoothstep(0.0, 0.34, d));
        vec3 n = normalize(vec3(s.x, 1.0, s.y * 1.25));
        vec3 r = reflect(v, n);
        r.y = abs(r.y) + 0.004;
        vec2 up = vec2(r.x / r.z * FAR + EYE_X, r.y / r.z * FAR);
        vec3 seen = sky(up, 0.0);
        // The skyline, drawn out down the water: five looks at it, each longer.
        vec3 town_seen = vec3(0.0);
        float soft = 1.6 + 1.6 * smoothstep(0.0, 0.2, d);
        for (int i = 0; i < 5; i++) {
            float f = float(i);
            vec2 q = vec2(mix(p.x, up.x, 0.55) + s.x * 0.05 * f, d * (0.62 + 0.21 * f) + s.y * (0.10 + 0.05 * f) * d * 4.0);
            q.y = abs(q.y);
            town_seen += screen(city(q, seen, soft), cars(vec2(q.x, q.y), 2.4) * 0.8);
        }
        seen = mix(seen, town_seen / 5.0, 0.86);
        float grazing = 1.0 - clamp(dot(-v, n), 0.0, 1.0);
        float mirror = mix(0.30, 1.0, pow(grazing, 3.2));
        vec3 deep = mix(v_sea, v_shoal, smoothstep(0.06, 0.40, d + s.y * 0.35));
        deep *= 0.90 + 1.1 * s.y;
        col = mix(deep, seen, mirror * 0.88);
        // The sun's road on it, and the moon's.
        vec3 sun = ray(v_place.xy);
        float hot = pow(max(dot(r, sun), 0.0), mix(900.0, 240.0, smoothstep(0.0, 0.3, d)));
        float day = smoothstep(-0.10, 0.03, v_place.y);
        col = screen(col, mix(v_sun, vec3(1.0, 0.95, 0.80), 0.45) * hot * 1.5 * day * (1.0 - 0.45 * smoothstep(0.3, 0.9, v_place.y)));
        if (v_amount.x > 0.05 && v_place.w > 0.0) {
            float cold = pow(max(dot(r, ray(v_place.zw)), 0.0), 260.0);
            col = screen(col, vec3(0.80, 0.85, 1.0) * cold * 0.55 * v_amount.x * sin(3.14159 * v_moon));
        }
        // Mist where it meets the land.
        col = mix(col, v_haze, 0.42 * exp(-d * 60.0));
    }

    // Two boats, on their way across.
    for (int i = 0; i < 2; i++) {
        float k = float(i), size = i == 0 ? 0.030 : 0.052, foot = i == 0 ? -0.020 : -0.072, way = i == 0 ? 1.0 : -1.0;
        float x = way * (fract(u_t / (i == 0 ? 520.0 : 390.0) + 0.38 + k * 0.17 + fract(u_day * 0.37)) * 2.9 - 1.45) - 0.95;
        vec2 at = vec2(x, foot + 0.0009 * sin(u_t * 0.9 + k));
        vec2 q = p + u_lean * vec2(0.012 + 0.006 * k, 0.005);
        // Its picture on the water first, broken.
        if (q.y < foot) {
            float shake = (texture(u_noise, vec2(q.x * 2.0, q.y * 26.0) + vec2(0.0, u_t * 0.05)).b - 0.5) * 0.020;
            vec4 b = boat(vec2(q.x + shake, 2.0 * foot - q.y), at, size, way, px * 3.0);
            col = mix(col, b.rgb * 0.75, b.a * 0.42 * smoothstep(size * 2.0, 0.0, foot - q.y));
        }
        vec4 b = boat(q, at, size, way, px * 0.9);
        col = mix(col, b.rgb, b.a);
        float lit = smoothstep(0.25, 0.6, v_amount.y);
        float r = length(q - at - vec2(-0.0005, size * 1.80));
        col = screen(col, vec3(1.0, 0.90, 0.70) * lit * (smoothstep(0.0024, 0.0008, r) + 0.35 * exp(-r * 190.0)));
    }

    float day = 1.0 - smoothstep(0.05, 0.40, v_amount.x);
    if (day > 0.0 && p.y > 0.05) col = mix(col, v_leaf * 0.22, birds(back) * 0.85 * day);

    vec4 a = palms(p + u_lean * vec2(0.020, 0.008), vec4(-0.978, -WATER, 0.5800, 0.7000), vec4(0.604545, 0.0, 0.395455, 0.7), 2.0, 0.8);
    col = mix(col, a.rgb, a.a);
    vec4 b = palms(p + u_lean * vec2(0.036, 0.014), vec4(-0.8333, -WATER, 0.8833, 1.0), vec4(0.0, 0.0, 0.602272, 1.0), 0.0, 1.0);
    col = mix(col, b.rgb, b.a);

    // A grain finer than a step of colour, so that the sky has no bands.
    float grain = texelFetch(u_noise, ivec2(gl_FragCoord.xy) & 511, 0).r;
    o = vec4(col + (grain - 0.5) / 160.0, 1.0);
}
