layout(location = 0) in vec3 a_pos;
uniform vec3 u_ball;
uniform float u_radius;
out vec3 v_pos;
void main() {
    v_pos = u_ball + a_pos * u_radius;
    gl_Position = project_world(v_pos);
}
