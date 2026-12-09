use std::{
    f32::consts::{PI, TAU},
    ops::Range,
};

use glam::{Mat4, Vec2, Vec3, Vec4, vec3, vec4};
use jumpyball_rust::{
    classic::{HEIGHT, WIDTH},
    game::{COLUMNS, Level, Player, ROWS, Theme, Tile},
};

pub const NEAR: f32 = 0.09;
pub const FAR: f32 = 80.0;
pub const FLIGHT_FAR: f32 = 160.0;
pub const BALL_RADIUS: f32 = 0.304;
pub const CHUNK_ROWS: i32 = 24;
const EYE_HEIGHT: f32 = 1.355;
const EYE_LEAD: f32 = 100.0 / 60.0;
const BALL_LEAD: f32 = 0.54;
const FOCAL: f32 = 234.0;
const ASPECT: f32 = WIDTH as f32 / HEIGHT as f32;
const HALF_VIEW_HEIGHT: f32 = HEIGHT as f32 * 0.5 / FOCAL;
const HORIZON: f32 = HEIGHT as f32 - 163.0 * 70.0 / 60.0;
const GROUND: f32 = -0.052;
const ROAD: f32 = 0.0;
pub const EDGE: f32 = 1.0;
pub const TERRAIN: f32 = 2.0;
pub const SIGN: f32 = 3.0;
pub type Vertex = [f32; 6];

pub fn ball_center(player: &Player) -> Vec3 {
    vec3(
        -player.x,
        BALL_RADIUS + player.y * 0.61,
        -player.row - BALL_LEAD,
    )
}

pub struct Camera {
    pub eye: Vec3,
    pub transform: Mat4,
    pub right: Vec3,
    pub up: Vec3,
    forward: Vec3,
}

impl Camera {
    pub fn follow(player: &Player) -> Self {
        let eye = vec3(-player.x, EYE_HEIGHT, -player.row + EYE_LEAD);
        let shift = 1.0 - 2.0 * HORIZON / HEIGHT as f32;
        let projection = Mat4::from_cols(
            vec4(2.0 * FOCAL / WIDTH as f32, 0.0, 0.0, 0.0),
            vec4(0.0, 2.0 * FOCAL / HEIGHT as f32, 0.0, 0.0),
            vec4(0.0, -shift, -(FAR + NEAR) / (FAR - NEAR), -1.0),
            vec4(0.0, 0.0, -2.0 * FAR * NEAR / (FAR - NEAR), 0.0),
        );
        Self {
            eye,
            transform: projection * Mat4::from_translation(-eye),
            right: Vec3::X,
            up: Vec3::Y,
            forward: Vec3::NEG_Z,
        }
    }

    pub fn sky_to_world(&self) -> Mat4 {
        Mat4::from_cols(
            (self.right * HALF_VIEW_HEIGHT * ASPECT).extend(0.0),
            (self.up * HALF_VIEW_HEIGHT).extend(0.0),
            self.forward.extend(0.0),
            Vec4::W,
        )
    }
}

pub struct FlightCamera {
    eye: Vec3,
    yaw: f32,
    pitch: f32,
}

impl FlightCamera {
    pub fn new(player: &Player) -> Self {
        Self {
            eye: Camera::follow(player).eye,
            yaw: 0.0,
            pitch: -((HEIGHT as f32 * 0.5 - HORIZON) / FOCAL).atan(),
        }
    }

    fn basis(&self) -> (Vec3, Vec3) {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        let forward = vec3(sin_yaw * cos_pitch, sin_pitch, -cos_yaw * cos_pitch);
        let right = vec3(cos_yaw, 0.0, sin_yaw);
        (forward, right)
    }

    pub fn update(&mut self, mouse: Vec2, movement: Vec3, boost: bool, seconds: f32) {
        const LOOK_SPEED: f32 = 0.003;
        const PITCH_LIMIT: f32 = 89.0_f32.to_radians();
        self.yaw = (self.yaw + mouse.x * LOOK_SPEED).rem_euclid(TAU);
        self.pitch = (self.pitch - mouse.y * LOOK_SPEED).clamp(-PITCH_LIMIT, PITCH_LIMIT);
        let (_, right) = self.basis();
        let forward = Vec3::Y.cross(right);
        let motion = right * movement.x + Vec3::Y * movement.y + forward * movement.z;
        let speed = if boost { 48.0 } else { 12.0 };
        self.eye += motion.clamp_length_max(1.0) * speed * seconds;
    }

    pub fn view(&self) -> Camera {
        let (forward, right) = self.basis();
        let projection =
            Mat4::perspective_rh_gl(2.0 * HALF_VIEW_HEIGHT.atan(), ASPECT, NEAR, FLIGHT_FAR);
        Camera {
            eye: self.eye,
            transform: projection * Mat4::look_to_rh(self.eye, forward, Vec3::Y),
            right,
            up: right.cross(forward),
            forward,
        }
    }
}

pub struct Course {
    pub vertices: Vec<Vertex>,
    pub chunks: Vec<Range<i32>>,
}

pub fn track_span(
    chunks: &[Range<i32>],
    player_row: i32,
    flight_eye_z: Option<f32>,
) -> Option<Range<i32>> {
    let (first, last) = if let Some(eye_z) = flight_eye_z {
        let distance = FLIGHT_FAR * 1.4;
        (
            (-eye_z - distance).floor() as i32,
            (-eye_z + distance).ceil() as i32,
        )
    } else {
        (player_row - 4, player_row + 24)
    };
    if last < -4 {
        return None;
    }
    let first_chunk = chunks.get((first.max(0) / CHUNK_ROWS) as usize)?;
    let last_index = ((last.max(0) / CHUNK_ROWS) as usize).min(chunks.len() - 1);
    Some(first_chunk.start..chunks[last_index].end)
}

impl Course {
    pub fn build(level: &Level) -> Self {
        let mut vertices = Vec::new();
        let mut chunks = Vec::new();
        for start in (0..ROWS as i32 + CHUNK_ROWS).step_by(CHUNK_ROWS as usize) {
            let first = vertices.len() as i32;
            let first_row = if start == 0 { -4 } else { start };
            for row in first_row..start + CHUNK_ROWS {
                let center_z = -(row as f32) - 0.5;
                face(
                    &mut vertices,
                    corners(0.0, center_z, GROUND, 256.0),
                    TERRAIN,
                );
                for col in 0..COLUMNS as i32 {
                    if level.tile(row, col) != Tile::Gap {
                        road_tile(&mut vertices, level, row, col);
                    }
                }
                if row == 4 && level.theme == Theme::Grass {
                    face(
                        &mut vertices,
                        [
                            vec3(-4.0, 0.0, -4.0),
                            vec3(-2.0, 0.0, -4.0),
                            vec3(-2.0, 0.80, -4.0),
                            vec3(-4.0, 0.80, -4.0),
                        ],
                        SIGN,
                    );
                }
            }
            chunks.push(first..vertices.len() as i32);
        }
        Self { vertices, chunks }
    }
}

fn road_tile(mesh: &mut Vec<Vertex>, level: &Level, row: i32, col: i32) {
    let center_x = col as f32 - 7.5;
    let center_z = -(row as f32) - 0.5;
    let top = corners(center_x, center_z, 0.0, 0.5);
    face(mesh, top, ROAD);
    let below = corners(center_x, center_z, GROUND, 0.5);
    for (edge, (row_offset, col_offset)) in
        [(-1, 0), (0, 1), (1, 0), (0, -1)].into_iter().enumerate()
    {
        if level.tile(row + row_offset, col + col_offset) == Tile::Gap {
            let next = (edge + 1) % 4;
            face(mesh, [below[edge], below[next], top[next], top[edge]], EDGE);
        }
    }
}

fn corners(center_x: f32, center_z: f32, height: f32, half_width: f32) -> [Vec3; 4] {
    [
        vec3(center_x - half_width, height, center_z + 0.5),
        vec3(center_x + half_width, height, center_z + 0.5),
        vec3(center_x + half_width, height, center_z - 0.5),
        vec3(center_x - half_width, height, center_z - 0.5),
    ]
}

fn face(mesh: &mut Vec<Vertex>, points: [Vec3; 4], material: f32) {
    let uv = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    mesh.extend([0, 1, 2, 0, 2, 3].map(|index| vertex(points[index], uv[index], material)));
}

fn vertex(position: Vec3, uv: [f32; 2], material: f32) -> Vertex {
    [position.x, position.y, position.z, uv[0], uv[1], material]
}

pub fn sphere() -> Vec<Vertex> {
    const RINGS: usize = 40;
    const SEGMENTS: usize = 72;
    let mut mesh = Vec::with_capacity(RINGS * SEGMENTS * 6);
    let on_sphere = |ring: usize, slice: usize| {
        let (sin_phi, cos_phi) = (ring as f32 / RINGS as f32 * PI).sin_cos();
        let (sin_theta, cos_theta) = (slice as f32 / SEGMENTS as f32 * TAU).sin_cos();
        let position = vec3(sin_phi * cos_theta, cos_phi, sin_phi * sin_theta);
        vertex(position, [0.0; 2], ROAD)
    };
    for ring in 0..RINGS {
        for slice in 0..SEGMENTS {
            let near = on_sphere(ring, slice);
            let next = on_sphere(ring, slice + 1);
            let far = on_sphere(ring + 1, slice);
            let corner = on_sphere(ring + 1, slice + 1);
            mesh.extend([near, corner, far, near, next, corner]);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use jumpyball_rust::game::{LEVELS, Run};

    #[test]
    fn flight_renders_track_chunks_near_the_camera_instead_of_the_ball() {
        let chunks: Vec<_> = (0..45).map(|index| index * 6..(index + 1) * 6).collect();
        assert_eq!(track_span(&chunks, 0, None), Some(0..12));
        let span = track_span(&chunks, 0, Some(-780.0)).unwrap();
        assert!(span.start > 0);
        assert!(span.contains(&(780 / CHUNK_ROWS * 6)));
        assert_eq!(track_span(&chunks, 0, Some(-2000.0)), None);
        assert_eq!(track_span(&chunks, 0, Some(1000.0)), None);
    }

    #[test]
    fn camera_matches_classic_ground_projection() {
        let run = Run::new(0, true);
        let camera = Camera::follow(&run.player);
        for distance in [0.0, 1.0, 4.0, 12.0, 17.0] {
            let clip = camera.transform * vec4(0.0, 0.0, -distance, 1.0);
            let screen_row = (1.0 - clip.y / clip.w) * HEIGHT as f32 * 0.5;
            let original = HEIGHT as f32 - 163.0 * 70.0 * distance / (60.0 * distance + 100.0);
            assert!((screen_row - original).abs() < 0.4);
        }
    }

    #[test]
    fn flight_moves_at_constant_altitude_and_keeps_a_finite_view_at_pitch_limits() {
        let run = Run::new(0, true);
        let mut flight = FlightCamera::new(&run.player);
        let start = Camera::follow(&run.player).eye;
        assert_eq!(flight.view().eye, start);
        flight.update(Vec2::new(PI / 2.0 / 0.003, 105.0), Vec3::Z, false, 1.0);
        assert!(flight.view().eye.abs_diff_eq(start + Vec3::X * 12.0, 0.001));
        assert!(flight.view().forward.y < -0.2);
        flight.update(Vec2::ZERO, Vec3::Y, true, 1.0);
        assert!((flight.view().eye.y - start.y - 48.0).abs() < 0.001);
        flight.update(Vec2::new(0.0, 2500.0), Vec3::ZERO, false, 0.0);
        let camera = flight.view();
        assert!(camera.transform.is_finite());
        assert!(camera.right.dot(camera.up).abs() < 0.001);
    }

    #[test]
    fn course_chunks_cover_the_track_and_only_grass_has_the_sign() {
        for index in 0..LEVELS {
            let course = Course::build(&Level::original(index));
            assert_eq!(course.chunks.len(), ROWS.div_ceil(CHUNK_ROWS as usize) + 1);
            assert_eq!(
                course.chunks.last().unwrap().end as usize,
                course.vertices.len()
            );
            assert!(
                course
                    .vertices
                    .iter()
                    .flatten()
                    .all(|value| value.is_finite())
            );
            let sign_vertices = course
                .vertices
                .iter()
                .filter(|entry| entry[5] == SIGN)
                .count();
            assert_eq!(sign_vertices, if index == 2 { 6 } else { 0 });
        }
    }

    #[test]
    fn sphere_faces_point_outward() {
        for triangle in sphere().chunks_exact(3) {
            let [first, second, third] =
                std::array::from_fn(|index| Vec3::from_slice(&triangle[index][..3]));
            let face_normal = (second - first).cross(third - first);
            if face_normal.length_squared() > 1e-10 {
                assert!(face_normal.dot(first) > 0.0);
            }
        }
    }
}
