mod raster;
mod sampling;

use std::f32::consts::PI;

use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3, vec4};
use jumpyball_rust::{
    bitmap::Rgb,
    classic::{HEIGHT, WIDTH},
    game::{Level, Run, Theme},
};

use crate::{
    textures::{Art, BACKDROP_HEIGHT, ThemeArt},
    world::{
        BALL_RADIUS, Camera, Course, EDGE, FAR, FLIGHT_FAR, FlightCamera, NEAR, SIGN, TERRAIN,
        ball_center, track_span,
    },
};
use raster::{Fragment, PIXELS, Target, Vertex};
use sampling::Sampler;

pub struct SoftwareRenderer {
    art: Art<Sampler>,
    course: Option<Course>,
    opaque: Target,
    frame: Vec<Rgb>,
}

impl SoftwareRenderer {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            art: Art::load(|image| Ok(Sampler::new(image)))?,
            course: None,
            opaque: Target::new(),
            frame: vec![[0; 3]; PIXELS],
        })
    }

    pub fn set_course(&mut self, level: &Level) {
        self.course = Some(Course::build(level));
    }

    pub fn frame(&mut self) -> &mut [Rgb] {
        &mut self.frame
    }

    pub fn draw(&mut self, run: Option<&Run>, flight: Option<&FlightCamera>, overlay: &[u8]) {
        if let Some(run) = run {
            let scene = Scene {
                camera: flight.map_or_else(|| Camera::follow(&run.player), FlightCamera::view),
                flight: flight.is_some(),
                ball: ball_center(&run.player),
                theme: run.level.theme,
                phase: usize::from(run.animation_ms() % 250 > 125),
                spin: (run.player.spin / 32 % 9) as f32,
                art: &self.art,
                track_art: self.art.theme(run.level.theme),
            };
            self.opaque.depth.fill(0.0);
            if let Some(course) = &self.course
                && let Some(span) = track_span(
                    &course.chunks,
                    run.player.row as i32,
                    scene.flight.then_some(scene.camera.eye.z),
                )
            {
                for triangle in
                    course.vertices[span.start as usize..span.end as usize].chunks_exact(3)
                {
                    let material = triangle[0][5];
                    let vertices = std::array::from_fn(|index| {
                        let [world_x, world_y, world_z, tex_u, tex_v, _] = triangle[index];
                        let position = vec3(world_x, world_y, world_z);
                        Vertex {
                            clip: scene.project(position),
                            position,
                            uv: vec2(tex_u, tex_v),
                        }
                    });
                    let top = if scene.flight || material == SIGN {
                        0
                    } else {
                        BACKDROP_HEIGHT as i32
                    };
                    self.opaque
                        .draw(vertices, top, |fragment| scene.shade(fragment, material));
                }
            }
            scene.background(&mut self.opaque);
            self.frame.copy_from_slice(&self.opaque.color);
            scene.glass_ball(&self.opaque, &mut self.frame);
        } else {
            self.frame.fill([0; 3]);
        }
        for (pixel, source) in self.frame.iter_mut().zip(overlay.chunks_exact(4)) {
            let alpha = u16::from(source[3]);
            if alpha == 255 {
                pixel.copy_from_slice(&source[..3]);
            } else if alpha != 0 {
                for (channel, &new) in pixel.iter_mut().zip(source) {
                    *channel = ((u16::from(*channel) * (255 - alpha)
                        + u16::from(new) * alpha
                        + 127)
                        / 255) as u8;
                }
            }
        }
    }
}

struct Scene<'a> {
    camera: Camera,
    flight: bool,
    ball: Vec3,
    theme: Theme,
    phase: usize,
    spin: f32,
    art: &'a Art<Sampler>,
    track_art: &'a ThemeArt<Sampler>,
}

impl Scene<'_> {
    fn project(&self, position: Vec3) -> Vec4 {
        let mut clip = self.camera.transform * position.extend(1.0);
        if !self.flight {
            clip.x *= classic_width(clip.w);
        }
        clip
    }

    fn shade(&self, fragment: Fragment, material: f32) -> Option<Rgb> {
        if material == SIGN {
            let [red, green, blue, alpha] = self.art.sign.sample(fragment.uv, 0);
            return (alpha >= 128).then_some([red, green, blue]);
        }
        let mut surface = vec2(fragment.position.x, fragment.position.z);
        let distance = fragment.distance;
        let lod = usize::from(distance > 3.5)
            + usize::from(distance > 6.0)
            + usize::from(distance > 10.0)
            + usize::from(distance > 16.0);
        let (color, mut brightness) = if material == TERRAIN {
            if !self.flight {
                let ndc = (fragment.column as f32 + 0.5) * (2.0 / WIDTH as f32) - 1.0;
                surface.x = self.camera.eye.x
                    + ndc * distance / (self.camera.transform.x_axis.x * classic_width(distance));
            }
            let color = if surface.x.abs() < 8.0 {
                self.track_art.gaps[self.phase].sample(surface, lod)
            } else {
                let flip = if self.phase == 1 && self.theme != Theme::Grass {
                    -1.0
                } else {
                    1.0
                };
                self.track_art
                    .sides
                    .sample(vec2(surface.x * 0.25, surface.y * flip), lod)
            };
            (color, 1.0)
        } else {
            let side = if material == EDGE { 0.67 } else { 1.0 };
            (
                self.track_art.road.sample(fragment.uv, lod),
                side * (1.0 - 0.11 * smoothstep(12.0, 22.0, distance)),
            )
        };
        let shadow_uv =
            (surface - vec2(self.ball.x, self.ball.z)) * vec2(1.22, 1.58) + vec2(0.5, 0.47);
        if self.ball.y >= BALL_RADIUS
            && shadow_uv.min_element() > 0.0
            && shadow_uv.max_element() < 1.0
        {
            let gain = (1.0 - (self.ball.y - BALL_RADIUS) * 0.83).clamp(0.0, 1.0);
            brightness *= 1.0 - self.art.shadow.blue(shadow_uv) * gain * 0.75;
        }
        let [red, green, blue, _] = color;
        Some([red, green, blue].map(|channel| (f32::from(channel) * brightness + 0.5) as u8))
    }

    fn background(&self, target: &mut Target) {
        let directions = self.camera.sky_to_world();
        for (index, (pixel, &depth)) in target.color.iter_mut().zip(&target.depth).enumerate() {
            if depth > 0.0 {
                continue;
            }
            let column = index % WIDTH as usize;
            let row = index / WIDTH as usize;
            let uv = if self.flight {
                let ndc = screen_ndc(column as i32, row as i32);
                let ray = (directions * vec4(ndc.x, ndc.y, 1.0, 0.0))
                    .truncate()
                    .normalize();
                flight_sky_uv(ray)
            } else {
                vec2(
                    (column as f32 + 0.5) / WIDTH as f32,
                    (row as f32 + 0.5) / BACKDROP_HEIGHT as f32,
                )
            };
            let [red, green, blue, _] = self.track_art.sky.sample(uv, 0);
            *pixel = [red, green, blue];
        }
    }

    fn glass_ball(&self, scene: &Target, output: &mut [Rgb]) {
        let eye_to_ball = self.ball - self.camera.eye;
        let radius_squared = BALL_RADIUS * BALL_RADIUS;
        let center_depth = self.project(self.ball).w;
        let far = if self.flight { FLIGHT_FAR } else { FAR };
        if eye_to_ball.length_squared() <= radius_squared
            || center_depth + BALL_RADIUS < NEAR
            || center_depth - BALL_RADIUS > far
        {
            return;
        }
        let (columns, rows) = if center_depth < NEAR + 2.0 * BALL_RADIUS {
            (0..WIDTH, 0..HEIGHT)
        } else {
            let mut min = Vec2::splat(f32::INFINITY);
            let mut max = Vec2::splat(f32::NEG_INFINITY);
            for x_offset in [-BALL_RADIUS, BALL_RADIUS] {
                for y_offset in [-BALL_RADIUS, BALL_RADIUS] {
                    for z_offset in [-BALL_RADIUS, BALL_RADIUS] {
                        let screen = raster::screen(
                            self.project(self.ball + vec3(x_offset, y_offset, z_offset)),
                        );
                        min = min.min(screen);
                        max = max.max(screen);
                    }
                }
            }
            raster::bounds(min, max, 0)
        };
        let inverse = self.camera.transform.inverse();
        let spin_up = if self.flight {
            self.camera.up
        } else {
            (-eye_to_ball).cross(Vec3::X).normalize_or_zero()
        };
        let offset_squared = eye_to_ball.length_squared();
        for row in rows {
            for column in columns.clone() {
                let ray = pixel_ray(inverse, self.camera.eye, column, row);
                let projection = eye_to_ball.dot(ray);
                let discriminant = projection * projection - offset_squared + radius_squared;
                if discriminant < 0.0 || projection <= 0.0 {
                    continue;
                }
                let position = self.camera.eye + ray * (projection - discriminant.sqrt());
                let clip = self.project(position);
                let index = (row * WIDTH + column) as usize;
                if clip.w < NEAR || clip.w > far || clip.w.recip() < scene.depth[index] {
                    continue;
                }
                let normal = (position - self.ball).normalize_or_zero();
                output[index] = self.glass_pixel(
                    &scene.color,
                    vec2(column as f32, row as f32),
                    spin_up,
                    ray,
                    normal,
                );
            }
        }
    }

    fn glass_pixel(
        &self,
        scene: &[Rgb],
        pixel: Vec2,
        spin_up: Vec3,
        ray: Vec3,
        normal: Vec3,
    ) -> Rgb {
        let spin_uv = vec2(normal.dot(self.camera.right), -normal.dot(spin_up)) * 0.47 + 0.5;
        let band = self
            .art
            .spin_sheet
            .blue(vec2((self.spin + spin_uv.x) / 9.0, spin_uv.y));
        let cosine = (-ray.dot(normal)).clamp(0.0, 1.0);
        let fresnel = 0.035 + 0.965 * (1.0 - cosine).powi(5);
        let inside = ray.refract(normal, 1.0 / 1.44);
        let chord = (-2.0 * BALL_RADIUS * normal.dot(inside)).max(0.0);
        let exit_normal = (normal + inside * (chord / BALL_RADIUS)).normalize_or_zero();
        let exit_ray = inside.refract(-exit_normal, 1.44);
        let bend = exit_ray - ray;
        let offset = vec2(
            bend.dot(self.camera.right) * 0.11 * WIDTH as f32,
            -bend.dot(self.camera.up) * 0.095 * HEIGHT as f32,
        );
        let source =
            (pixel + offset).clamp(Vec2::ZERO, vec2((WIDTH - 1) as f32, (HEIGHT - 1) as f32));
        let [red, green, blue] = scene[source.y as usize * WIDTH as usize + source.x as usize];
        let mut transmission =
            rgb(red, green, blue) * (Vec3::ONE - vec3(0.14, 0.10, 0.065) * chord);
        let mirror = ray.reflect(normal);
        let sky_uv = if self.flight {
            flight_sky_uv(mirror)
        } else {
            vec2(
                0.5 + mirror.x.atan2(mirror.z.abs().max(0.05)) * 0.34,
                1.0 - mirror.y * 1.26,
            )
        };
        let [red, green, blue, _] = self.track_art.sky.sample(sky_uv, 0);
        let reflection = rgb(red, green, blue);
        let (tint, opacity) = if self.theme == Theme::Ice {
            let luminance = transmission.dot(vec3(0.21, 0.72, 0.07));
            transmission = transmission.lerp(Vec3::splat(luminance), 0.46);
            (vec3(0.025, 0.027, 0.031), 0.34 + 0.53 * band)
        } else {
            (vec3(0.94, 0.95, 0.96), 0.23 + 0.55 * band)
        };
        let highlight = mirror
            .dot(vec3(-0.27, 0.77, 0.57).normalize())
            .max(0.0)
            .powi(34);
        let color = transmission
            .lerp(tint, opacity)
            .lerp(reflection, fresnel * 0.87)
            + highlight * vec3(0.34, 0.35, 0.36);
        color
            .clamp(Vec3::ZERO, Vec3::ONE)
            .to_array()
            .map(|channel| (channel * 255.0 + 0.5) as u8)
    }
}

fn rgb(red: u8, green: u8, blue: u8) -> Vec3 {
    vec3(f32::from(red), f32::from(green), f32::from(blue)) / 255.0
}

fn classic_width(depth: f32) -> f32 {
    (1.0 - (depth - 2.25).max(0.0) * 0.045).max(0.09)
}

fn smoothstep(min: f32, max: f32, value: f32) -> f32 {
    let ratio = ((value - min) / (max - min)).clamp(0.0, 1.0);
    ratio * ratio * (3.0 - 2.0 * ratio)
}

fn screen_ndc(column: i32, row: i32) -> Vec2 {
    vec2(
        (column as f32 + 0.5) * (2.0 / WIDTH as f32) - 1.0,
        1.0 - (row as f32 + 0.5) * (2.0 / HEIGHT as f32),
    )
}

fn pixel_ray(inverse: Mat4, eye: Vec3, column: i32, row: i32) -> Vec3 {
    let ndc = screen_ndc(column, row);
    let world = inverse * vec4(ndc.x, ndc.y, 0.0, 1.0);
    (world.truncate() - eye * world.w).normalize_or_zero()
}

fn flight_sky_uv(ray: Vec3) -> Vec2 {
    let elevation = ray.y.clamp(0.0, 1.0);
    if elevation == 0.0 {
        return vec2(0.5, 1.0);
    }
    let azimuth = (ray.x / vec2(ray.x, ray.z).length().max(0.001))
        .clamp(-1.0, 1.0)
        .asin()
        / PI;
    let width = smoothstep(0.0, 0.08, elevation) * (1.0 - smoothstep(0.88, 1.0, elevation));
    vec2(0.5 + azimuth * width, 1.0 - elevation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jumpyball_rust::game::{Controls, LEVELS};

    #[test]
    fn software_renders_all_courses_and_changes_with_the_flight_camera() {
        let mut renderer = SoftwareRenderer::new().unwrap();
        let mut previous = vec![[0; 3]; PIXELS];
        for level in 0..LEVELS {
            let mut run = Run::new(level, true);
            for _ in 0..420 {
                run.step(Controls {
                    up: true,
                    ..Controls::default()
                });
            }
            renderer.set_course(&run.level);
            renderer.draw(Some(&run), None, &[]);
            assert!(
                renderer
                    .opaque
                    .depth
                    .iter()
                    .filter(|&&depth| depth > 0.0)
                    .count()
                    > PIXELS / 4
            );
            assert_ne!(renderer.frame, renderer.opaque.color);
            assert_ne!(renderer.frame, previous);
            previous.copy_from_slice(&renderer.frame);
            let mut flight = FlightCamera::new(&run.player);
            flight.update(vec2(0.0, 140.0), Vec3::Y, false, 0.7);
            renderer.draw(Some(&run), Some(&flight), &[]);
            assert!(
                renderer
                    .opaque
                    .depth
                    .iter()
                    .filter(|&&depth| depth > 0.0)
                    .count()
                    > PIXELS / 4
            );
            assert_ne!(renderer.frame, previous);
        }
    }

    #[test]
    fn transparent_hud_is_composited_over_the_frame() {
        let mut renderer = SoftwareRenderer::new().unwrap();
        renderer.draw(None, None, &[200, 100, 0, 128, 10, 20, 30, 255]);
        assert_eq!(&renderer.frame[..3], &[[100, 50, 0], [10, 20, 30], [0; 3]]);
    }
}
