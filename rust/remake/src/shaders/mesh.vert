layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in float a_material;
out vec3 v_pos;
out vec2 v_uv;
flat out int v_material;
void main() {
    v_pos = a_pos;
    v_uv = a_uv;
    v_material = int(a_material);
    gl_Position = project_world(a_pos);
}
