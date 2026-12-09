in vec3 v_pos;
uniform sampler2D u_scene;
uniform sampler2D u_depth;
uniform sampler2D u_sky;
uniform sampler2D u_spin_sheet;
uniform vec3 u_ball;
uniform vec3 u_eye;
uniform vec3 u_camera_right;
uniform vec3 u_camera_up;
uniform float u_radius;
uniform vec2 u_clip_planes;
uniform vec2 u_viewport_origin;
uniform float u_ball_frame;
uniform int u_dark_ball;
out vec4 out_color;

float linear_depth(float depth) {
    return u_clip_planes.x * u_clip_planes.y / (u_clip_planes.y - depth * (u_clip_planes.y - u_clip_planes.x));
}

vec3 sky_color(vec3 ray) {
    if (u_free_camera != 0) return texture(u_sky, flight_sky_uv(ray)).rgb;
    float column = 0.5 + atan(ray.x, max(0.05, abs(ray.z))) * 0.34;
    return texture(u_sky, vec2(column, 1.0 - ray.y * 1.26)).rgb;
}

vec3 trace_scene(vec3 origin, vec3 ray, vec3 fallback, float extent) {
    for (int step_index = 0; step_index < 22; ++step_index) {
        float distance = 0.023 + pow(float(step_index + 1) / 22.0, 1.9) * extent;
        vec4 projected = project_world(origin + ray * distance);
        if (projected.w < u_clip_planes.x) break;
        vec3 uvz = projected.xyz / projected.w * 0.5 + 0.5;
        float edge = min(min(uvz.x, uvz.y), 1.0 - max(uvz.x, uvz.y));
        if (edge <= 0.0 || uvz.z >= 1.0) break;
        float scene_depth = texture(u_depth, uvz.xy).r;
        float gap = linear_depth(uvz.z) - linear_depth(scene_depth);
        float tolerance = 0.12 + 0.12 * distance;
        if (gap >= 0.0 && gap < tolerance) {
            float confidence = (1.0 - smoothstep(0.015, tolerance, gap)) * smoothstep(0.0, 0.05, edge);
            return mix(fallback, texture(u_scene, uvz.xy).rgb, confidence);
        }
    }
    return fallback;
}

void main() {
    vec2 uv = (gl_FragCoord.xy - u_viewport_origin) / vec2(textureSize(u_depth, 0));
    if (gl_FragCoord.z > texture(u_depth, uv).r) discard;

    vec3 normal = normalize(v_pos - u_ball);
    vec3 incident = normalize(v_pos - u_eye);
    vec2 spin_uv;
    if (u_free_camera != 0) {
        spin_uv = vec2(dot(normal, u_camera_right), -dot(normal, u_camera_up));
    } else {
        vec3 towards_camera = normalize(u_eye - u_ball);
        vec3 up = normalize(cross(towards_camera, vec3(1.0, 0.0, 0.0)));
        spin_uv = vec2(normal.x, -dot(normal, up));
    }
    vec2 ball_uv = spin_uv * 0.47 + 0.5;
    float band = texture(u_spin_sheet, vec2((u_ball_frame + ball_uv.x) / 9.0, ball_uv.y)).b;
    float cosine = max(0.0, dot(-incident, normal));
    float fresnel = 0.035 + 0.965 * pow(1.0 - cosine, 5.0);

    const float ior = 1.44;
    vec3 inside = refract(incident, normal, 1.0 / ior);
    vec3 entry = u_ball + normal * u_radius;
    float chord = max(0.0, -2.0 * dot(entry - u_ball, inside));
    vec3 exit_point = entry + inside * chord;
    vec3 exit_normal = normalize(exit_point - u_ball);
    vec3 exit_ray = refract(inside, -exit_normal, ior);
    if (length(exit_ray) < 0.1) exit_ray = reflect(inside, -exit_normal);
    vec2 bend = exit_ray.xy - incident.xy;
    if (u_free_camera != 0) {
        vec3 delta = exit_ray - incident;
        bend = vec2(dot(delta, u_camera_right), dot(delta, u_camera_up));
    }
    vec2 bent_uv = clamp(uv + bend * vec2(0.11, 0.095), 0.001, 0.999);
    vec3 transmission = trace_scene(exit_point, exit_ray, texture(u_scene, bent_uv).rgb, 15.0);
    transmission *= exp(-chord * vec3(0.14, 0.10, 0.065));
    vec3 mirror = reflect(incident, normal);
    vec3 reflection = trace_scene(v_pos, mirror, sky_color(mirror), 8.0);

    bool dark = u_dark_ball != 0;
    vec3 tint = dark ? vec3(0.025, 0.027, 0.031) : vec3(0.94, 0.95, 0.96);
    if (dark) {
        float luminance = dot(transmission, vec3(0.21, 0.72, 0.07));
        transmission = mix(transmission, vec3(luminance), 0.46);
    }
    float opacity = dark ? 0.34 + 0.53 * band : 0.23 + 0.55 * band;
    vec3 body = mix(transmission, tint, opacity);
    float highlight = pow(max(0.0, dot(mirror, normalize(vec3(-0.27, 0.77, 0.57)))), 34.0);
    vec3 glass = mix(body, reflection, fresnel * 0.87) + highlight * vec3(0.34, 0.35, 0.36);
    out_color = vec4(glass, 1.0);
}
