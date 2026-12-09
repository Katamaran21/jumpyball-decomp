use std::ops::Range;

use glam::{Vec2, Vec3, Vec4, vec2, vec3};
use jumpyball_rust::{
    bitmap::Rgb,
    classic::{HEIGHT, WIDTH},
};

pub const PIXELS: usize = (WIDTH * HEIGHT) as usize;

#[derive(Clone, Copy, Default)]
pub struct Vertex {
    pub clip: Vec4,
    pub position: Vec3,
    pub uv: Vec2,
}

impl Vertex {
    fn lerp(self, other: Self, fraction: f32) -> Self {
        Self {
            clip: self.clip.lerp(other.clip, fraction),
            position: self.position.lerp(other.position, fraction),
            uv: self.uv.lerp(other.uv, fraction),
        }
    }
}

pub fn screen(clip: Vec4) -> Vec2 {
    vec2(1.0 + clip.x / clip.w, 1.0 - clip.y / clip.w) * vec2(WIDTH as f32, HEIGHT as f32) * 0.5
}

pub fn bounds(min: Vec2, max: Vec2, top: i32) -> (Range<i32>, Range<i32>) {
    (
        (min.x.floor() as i32).max(0)..(max.x.ceil() as i32).min(WIDTH),
        (min.y.floor() as i32).max(top)..(max.y.ceil() as i32).min(HEIGHT),
    )
}

pub struct Fragment {
    pub column: i32,
    pub distance: f32,
    pub position: Vec3,
    pub uv: Vec2,
}

pub struct Target {
    pub color: Vec<Rgb>,
    pub depth: Vec<f32>,
}

impl Target {
    pub fn new() -> Self {
        Self {
            color: vec![[0; 3]; PIXELS],
            depth: vec![0.0; PIXELS],
        }
    }

    pub fn draw(
        &mut self,
        triangle: [Vertex; 3],
        top: i32,
        mut shade: impl FnMut(Fragment) -> Option<Rgb>,
    ) {
        let near = |vertex: Vertex| vertex.clip.w + vertex.clip.z;
        let far = |vertex: Vertex| vertex.clip.w - vertex.clip.z;
        if triangle
            .iter()
            .all(|&vertex| near(vertex) >= 0.0 && far(vertex) >= 0.0)
        {
            self.rasterize(triangle, top, &mut shade);
            return;
        }
        let mut clipped_near = [Vertex::default(); 6];
        let count = clip_plane(&triangle, &mut clipped_near, near);
        if count < 3 {
            return;
        }
        let mut clipped = [Vertex::default(); 6];
        let count = clip_plane(&clipped_near[..count], &mut clipped, far);
        for index in 2..count {
            self.rasterize(
                [clipped[0], clipped[index - 1], clipped[index]],
                top,
                &mut shade,
            );
        }
    }

    fn rasterize(
        &mut self,
        triangle: [Vertex; 3],
        top: i32,
        shade: &mut impl FnMut(Fragment) -> Option<Rgb>,
    ) {
        let [first, second, third] = triangle.map(|vertex| screen(vertex.clip));
        let area = (second - first).perp_dot(third - first);
        if !area.is_finite() || area.abs() < 0.00001 {
            return;
        }
        let (columns, rows) = bounds(
            first.min(second).min(third),
            first.max(second).max(third),
            top,
        );
        if columns.is_empty() || rows.is_empty() {
            return;
        }
        let [near_first, near_second, near_third] = triangle.map(|vertex| vertex.clip.w.recip());
        let inverse_w = vec3(near_first, near_second, near_third);
        let edge_first = third - second;
        let edge_second = first - third;
        let edge_third = second - first;
        let delta = -vec3(edge_first.y, edge_second.y, edge_third.y) / area;
        for row in rows {
            let point = vec2(columns.start as f32 + 0.5, row as f32 + 0.5);
            let mut weights = vec3(
                edge_first.perp_dot(point - second),
                edge_second.perp_dot(point - third),
                edge_third.perp_dot(point - first),
            ) / area;
            for column in columns.clone() {
                if weights.min_element() >= -0.000001 {
                    let index = (row * WIDTH + column) as usize;
                    let adjusted = weights * inverse_w;
                    let depth = adjusted.element_sum();
                    if depth > self.depth[index] {
                        let distance = depth.recip();
                        let factors = adjusted * distance;
                        let position = triangle[0].position * factors.x
                            + triangle[1].position * factors.y
                            + triangle[2].position * factors.z;
                        let uv = triangle[0].uv * factors.x
                            + triangle[1].uv * factors.y
                            + triangle[2].uv * factors.z;
                        if let Some(color) = shade(Fragment {
                            column,
                            distance,
                            position,
                            uv,
                        }) {
                            self.color[index] = color;
                            self.depth[index] = depth;
                        }
                    }
                }
                weights += delta;
            }
        }
    }
}

fn clip_plane(
    vertices: &[Vertex],
    output: &mut [Vertex; 6],
    distance: impl Fn(Vertex) -> f32,
) -> usize {
    let mut count = 0;
    let mut previous = *vertices.last().unwrap();
    let mut previous_distance = distance(previous);
    for &next in vertices {
        let next_distance = distance(next);
        if (previous_distance >= 0.0) != (next_distance >= 0.0) {
            let fraction = previous_distance / (previous_distance - next_distance);
            output[count] = previous.lerp(next, fraction);
            count += 1;
        }
        if next_distance >= 0.0 {
            output[count] = next;
            count += 1;
        }
        previous = next;
        previous_distance = next_distance;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec4;

    fn triangle(distance: f32) -> [Vertex; 3] {
        [vec2(-0.5, -0.5), vec2(0.5, -0.5), vec2(0.0, 0.5)].map(|point| Vertex {
            clip: vec4(point.x * distance, point.y * distance, 0.0, distance),
            ..Vertex::default()
        })
    }

    #[test]
    fn depth_rejects_further_fragments_and_discard_does_not_write_depth() {
        let mut target = Target::new();
        target.draw(triangle(0.5), 0, |_| None);
        target.draw(triangle(1.0), 0, |_| Some([255, 0, 0]));
        target.draw(triangle(4.0), 0, |_| Some([0, 0, 255]));
        let index = (HEIGHT / 2 * WIDTH + WIDTH / 2) as usize;
        assert_eq!(target.color[index], [255, 0, 0]);
        assert!((target.depth[index] - 1.0).abs() < 0.0001);
        assert_eq!(target.depth[0], 0.0);
    }

    #[test]
    fn near_plane_clips_a_crossing_triangle_and_culls_one_behind_it() {
        let mut target = Target::new();
        let mut cross = triangle(1.0);
        cross[2].clip.z = -2.0;
        target.draw(cross, 0, |_| Some([255; 3]));
        let center = (HEIGHT / 2 * WIDTH + WIDTH / 2) as usize;
        assert_eq!(target.color[center], [255; 3]);
        assert_eq!(target.depth[(HEIGHT / 3 * WIDTH + WIDTH / 2) as usize], 0.0);
        let hidden = cross.map(|mut vertex| {
            vertex.clip.z = -3.0;
            vertex
        });
        target.draw(hidden, 0, |_| {
            panic!("triangle behind the near plane was rasterized")
        });
    }
}
