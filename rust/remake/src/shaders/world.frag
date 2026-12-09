in vec3 v_pos;
in vec2 v_uv;
flat in int v_material;
uniform sampler2D u_road;
uniform sampler2D u_gap;
uniform sampler2D u_sides;
uniform sampler2D u_sign;
uniform sampler2D u_shadow;
uniform vec3 u_ball;
uniform vec3 u_eye;
uniform float u_ground_top;
uniform float u_view_width;
uniform float u_radius;
uniform float u_water_flip;
out vec4 out_color;

void main() {
    if (v_material == 3) {
        vec4 sign_color = texture(u_sign, v_uv);
        if (sign_color.a < 0.5) discard;
        out_color = vec4(sign_color.rgb, 1.0);
        return;
    }
    if (u_free_camera == 0 && gl_FragCoord.y > u_ground_top) discard;

    vec3 color;
    vec2 surface_xz = v_pos.xz;
    if (v_material == 2) {
        if (u_free_camera == 0) {
            vec4 tile_clip = project_world(vec3(u_eye.x + 1.0, v_pos.y, v_pos.z));
            float screen_column = gl_FragCoord.x / u_view_width * 2.0 - 1.0;
            surface_xz.x = u_eye.x + screen_column * tile_clip.w / tile_clip.x;
        }
        color = abs(surface_xz.x) < 8.0
            ? texture(u_gap, surface_xz).rgb
            : texture(u_sides, vec2(surface_xz.x * 0.25, surface_xz.y * u_water_flip)).rgb;
    } else {
        float edge_shade = v_material == 1 ? 0.67 : 1.0;
        color = texture(u_road, v_uv).rgb * edge_shade;
        float distance_from_eye = u_free_camera != 0 ? length(u_eye - v_pos) : u_eye.z - v_pos.z;
        color *= mix(1.0, 0.89, smoothstep(12.0, 22.0, distance_from_eye));
    }

    vec2 shadow_uv = (surface_xz - u_ball.xz) * vec2(1.22, 1.58) + vec2(0.5, 0.47);
    float shadow_gain = clamp(1.0 - (u_ball.y - u_radius) * 0.83, 0.0, 1.0);
    if (u_ball.y >= u_radius && all(greaterThan(shadow_uv, vec2(0.0))) && all(lessThan(shadow_uv, vec2(1.0)))) {
        color *= 1.0 - texture(u_shadow, shadow_uv).b * shadow_gain * 0.75;
    }
    out_color = vec4(color, 1.0);
}
