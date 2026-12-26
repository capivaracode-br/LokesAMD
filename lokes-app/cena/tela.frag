// The bay on the window: shaded where the words are, or behind the dark page of the other tabs.
in vec2 v_uv;
out vec4 o;
uniform sampler2D u_bay, u_glass, u_noise;
uniform vec2 u_px;       // the window, in points
uniform float u_page;    // 0: the bay; 1: the page
uniform float u_shade;   // how dark the words' side gets

void main() {
    vec3 bay = texture(u_bay, v_uv).rgb;
    vec3 far = texture(u_glass, vec2(v_uv.x, 1.0 - v_uv.y)).rgb;
    float x = v_uv.x * u_px.x, y = (1.0 - v_uv.y) * u_px.y;
    float words = smoothstep(780.0, 120.0, x);
    float foot = smoothstep(190.0, 0.0, u_px.y - y);
    float head = smoothstep(150.0, 0.0, y);
    float dark = 1.0 - (1.0 - u_shade * words) * (1.0 - 0.50 * foot) * (1.0 - 0.38 * head);
    vec3 night = vec3(0.028, 0.018, 0.055);
    vec3 col = mix(bay, night + far * 0.10, dark);
    // The page: almost black, with the hour's colour in it, and what the sky has still there.
    vec3 page = vec3(0.036, 0.027, 0.060) + far * 0.130 + bay * 0.075;
    col = mix(col, page, u_page);
    float grain = texelFetch(u_noise, ivec2(gl_FragCoord.xy + 91.0) & 511, 0).g;
    o = vec4(col + (grain - 0.5) / 170.0, 1.0);
}
