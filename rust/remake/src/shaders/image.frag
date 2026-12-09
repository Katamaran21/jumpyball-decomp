in vec2 v_uv;
uniform sampler2D u_image;
uniform int u_flip;
uniform float u_v_scale;
uniform mat4 u_sky_to_world;
out vec4 out_color;
void main() {
    if (u_free_camera != 0) {
        vec3 ray = normalize((u_sky_to_world * vec4(v_uv * 2.0 - 1.0, 1.0, 0.0)).xyz);
        out_color = texture(u_image, flight_sky_uv(ray));
        return;
    }
    float row = u_flip != 0 ? 1.0 - v_uv.y : v_uv.y;
    out_color = texture(u_image, vec2(v_uv.x, row * u_v_scale));
}
