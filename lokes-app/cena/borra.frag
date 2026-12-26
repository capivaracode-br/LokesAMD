// The bay blurred, small: what the glass panels show. One way at a time.
in vec2 v_uv;
out vec4 o;
uniform sampler2D u_from;
uniform vec2 u_step;
uniform float u_level;
uniform float u_over;     // 1: turned over

void main() {
    vec2 at = vec2(v_uv.x, mix(v_uv.y, 1.0 - v_uv.y, u_over));
    vec3 sum = vec3(0.0);
    float all = 0.0;
    for (int i = -7; i <= 7; i++) {
        float x = float(i) / 3.4;
        float w = exp(-0.5 * x * x);
        sum += w * textureLod(u_from, at + u_step * float(i), u_level).rgb;
        all += w;
    }
    o = vec4(sum / all, 1.0);
}
