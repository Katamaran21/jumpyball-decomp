uniform mat4 u_viewproj;
uniform int u_free_camera;

vec4 project_world(vec3 point) {
    vec4 clip = u_viewproj * vec4(point, 1.0);
    if (u_free_camera == 0) {
        float width_scale = max(0.09, 1.0 - max(clip.w - 2.25, 0.0) * 0.045);
        clip.x *= width_scale;
    }
    return clip;
}

vec2 flight_sky_uv(vec3 ray) {
    float elevation = clamp(ray.y, 0.0, 1.0);
    float azimuth = asin(clamp(ray.x / max(0.001, length(ray.xz)), -1.0, 1.0)) / 3.14159265;
    float width = smoothstep(0.0, 0.08, elevation) * (1.0 - smoothstep(0.88, 1.0, elevation));
    return vec2(0.5 + azimuth * width, 1.0 - elevation);
}
