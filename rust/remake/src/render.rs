use std::{collections::HashMap, ops::Range, rc::Rc};

use glam::Mat4;
use glow::{Context, HasContext};
use jumpyball_rust::{
    bitmap::Rgb,
    classic::{HEIGHT, WIDTH},
    game::{Level, Run, Theme},
};

use crate::{
    textures::{Art, BACKDROP_HEIGHT, Texture},
    world::{
        self, BALL_RADIUS, Camera, Course, FAR, FLIGHT_FAR, FlightCamera, NEAR, ball_center,
        track_span,
    },
};

const FULLSCREEN: &str = include_str!("shaders/fullscreen.vert");
const IMAGE: &str = include_str!("shaders/image.frag");
const PROJECTION: &str = include_str!("shaders/common.glsl");

pub struct Renderer {
    gl: Rc<Context>,
    world: Program,
    glass: Program,
    image: Program,
    screen: Mesh,
    track: Mesh,
    sphere: Mesh,
    art: Art<Texture>,
    overlay: Texture,
    chunks: Vec<Range<i32>>,
    targets: Option<Targets>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Portrait {
    pub origin: (i32, i32),
    pub size: (u32, u32),
}

impl Portrait {
    pub fn fit((width, height): (u32, u32)) -> Option<Self> {
        let unit = (width / 3).min(height / 4);
        (unit != 0).then(|| {
            let size = (unit * 3, unit * 4);
            Self {
                origin: (
                    ((width - size.0) / 2) as i32,
                    ((height - size.1) / 2) as i32,
                ),
                size,
            }
        })
    }
}

impl Renderer {
    pub fn new(gl: Context) -> Result<Self, String> {
        let gl = Rc::new(gl);
        let scene_shader = |source: &str| format!("#version 330 core\n{PROJECTION}\n{source}");
        let world = Program::new(
            &gl,
            "track",
            &scene_shader(include_str!("shaders/mesh.vert")),
            &scene_shader(include_str!("shaders/world.frag")),
        )?;
        let glass = Program::new(
            &gl,
            "glass",
            &scene_shader(include_str!("shaders/ball.vert")),
            &scene_shader(include_str!("shaders/glass.frag")),
        )?;
        let image = Program::new(&gl, "bitmap", FULLSCREEN, &scene_shader(IMAGE))?;
        let mut sphere = Mesh::new(&gl, &[3, 2, 1])?;
        sphere.upload(&world::sphere(), glow::STATIC_DRAW);
        Ok(Self {
            world,
            glass,
            image,
            sphere,
            screen: Mesh::new(&gl, &[])?,
            track: Mesh::new(&gl, &[3, 2, 1])?,
            art: Art::load(|image| Texture::upload(&gl, image))?,
            overlay: Texture::pixel_buffer(&gl, WIDTH, HEIGHT)?,
            gl,
            chunks: Vec::new(),
            targets: None,
        })
    }

    pub fn set_course(&mut self, level: &Level) {
        let course = Course::build(level);
        self.track.upload(&course.vertices, glow::STATIC_DRAW);
        self.chunks = course.chunks;
    }

    pub fn prepare(&mut self, size: (u32, u32)) -> Result<(), String> {
        if self
            .targets
            .as_ref()
            .is_none_or(|targets| targets.size != size)
        {
            self.targets = Some(Targets::new(&self.gl, size)?);
        }
        Ok(())
    }

    pub fn draw(
        &mut self,
        size: (u32, u32),
        run: Option<&Run>,
        flight: Option<&FlightCamera>,
        overlay: &[u8],
    ) -> Result<(), String> {
        let Some(portrait) = Portrait::fit(size) else {
            return Ok(());
        };
        self.overlay.write_rgba(overlay);
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl.disable(glow::DEPTH_TEST);
            self.gl.disable(glow::CULL_FACE);
            self.gl.disable(glow::BLEND);
            self.gl.clear_color(0.0, 0.0, 0.0, 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
            self.gl.viewport(
                portrait.origin.0,
                portrait.origin.1,
                portrait.size.0 as i32,
                portrait.size.1 as i32,
            );
        }
        if let Some(run) = run {
            self.draw_game(&portrait, run, flight)?;
            unsafe {
                self.gl.enable(glow::BLEND);
                self.gl
                    .blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            }
        }
        self.overlay.bind(0);
        self.draw_image(true, 1.0, None);
        unsafe { self.gl.disable(glow::BLEND) };
        Ok(())
    }

    fn draw_game(
        &mut self,
        portrait: &Portrait,
        run: &Run,
        flight: Option<&FlightCamera>,
    ) -> Result<(), String> {
        self.prepare(portrait.size)?;
        let targets = self.targets.as_ref().unwrap();
        let gl = &self.gl;
        let (width, height) = portrait.size;
        let camera = flight.map_or_else(|| Camera::follow(&run.player), FlightCamera::view);
        let free_camera = flight.is_some();
        let ball = ball_center(&run.player);
        let art = self.art.theme(run.level.theme);
        let phase = usize::from(run.animation_ms() % 250 > 125);
        unsafe {
            gl.viewport(0, 0, width as i32, height as i32);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(targets.fbo));
            gl.depth_mask(true);
            gl.clear(glow::DEPTH_BUFFER_BIT);
        }
        art.sky.bind(0);
        self.draw_image(
            true,
            HEIGHT as f32 / BACKDROP_HEIGHT as f32,
            free_camera.then(|| camera.sky_to_world()),
        );

        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
        }
        self.world.bind();
        self.world.matrix("u_viewproj", camera.transform);
        self.world.integer("u_free_camera", i32::from(free_camera));
        self.world.vec3("u_eye", camera.eye.to_array());
        self.world.vec3("u_ball", ball.to_array());
        self.world.scalar("u_radius", BALL_RADIUS);
        self.world.scalar("u_view_width", width as f32);
        self.world.scalar(
            "u_ground_top",
            height as f32 * (1.0 - BACKDROP_HEIGHT as f32 / HEIGHT as f32),
        );
        self.world.scalar(
            "u_water_flip",
            if phase == 1 && run.level.theme != Theme::Grass {
                -1.0
            } else {
                1.0
            },
        );
        for (unit, (name, texture)) in [
            ("u_road", &art.road),
            ("u_gap", &art.gaps[phase]),
            ("u_sides", &art.sides),
            ("u_sign", &self.art.sign),
            ("u_shadow", &self.art.shadow),
        ]
        .into_iter()
        .enumerate()
        {
            texture.bind(unit as u32);
            self.world.integer(name, unit as i32);
        }
        if let Some(span) = track_span(
            &self.chunks,
            run.player.row as i32,
            free_camera.then_some(camera.eye.z),
        ) {
            self.track.draw(span.start, span.end - span.start);
        }

        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(
                portrait.origin.0,
                portrait.origin.1,
                width as i32,
                height as i32,
            );
            gl.disable(glow::DEPTH_TEST);
            gl.depth_mask(false);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(targets.color));
        }
        self.draw_image(false, 1.0, None);

        unsafe {
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(targets.depth));
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
        }
        art.sky.bind(2);
        self.art.spin_sheet.bind(3);
        self.glass.bind();
        self.glass.matrix("u_viewproj", camera.transform);
        self.glass.integer("u_free_camera", i32::from(free_camera));
        if free_camera {
            self.glass.vec3("u_camera_right", camera.right.to_array());
            self.glass.vec3("u_camera_up", camera.up.to_array());
        }
        self.glass.vec3("u_eye", camera.eye.to_array());
        self.glass.vec3("u_ball", ball.to_array());
        self.glass.integer("u_scene", 0);
        self.glass.integer("u_depth", 1);
        self.glass.integer("u_sky", 2);
        self.glass.integer("u_spin_sheet", 3);
        self.glass
            .integer("u_dark_ball", i32::from(run.level.theme == Theme::Ice));
        self.glass
            .scalar("u_ball_frame", (run.player.spin / 32 % 9) as f32);
        self.glass.scalar("u_radius", BALL_RADIUS);
        self.glass.vec2(
            "u_clip_planes",
            [NEAR, if free_camera { FLIGHT_FAR } else { FAR }],
        );
        self.glass.vec2(
            "u_viewport_origin",
            [portrait.origin.0 as f32, portrait.origin.1 as f32],
        );
        self.sphere.draw(0, self.sphere.count);
        unsafe { gl.disable(glow::CULL_FACE) };
        Ok(())
    }

    fn draw_image(&self, flip: bool, vertical_scale: f32, sky_to_world: Option<Mat4>) {
        self.image.bind();
        self.image.integer("u_image", 0);
        self.image.integer("u_flip", i32::from(flip));
        self.image.scalar("u_v_scale", vertical_scale);
        self.image
            .integer("u_free_camera", i32::from(sky_to_world.is_some()));
        if let Some(transform) = sky_to_world {
            self.image.matrix("u_sky_to_world", transform);
        }
        self.screen.draw(0, 3);
    }

    pub fn screenshot(&self, (width, height): (u32, u32)) -> Result<Vec<Rgb>, String> {
        let mut bytes = vec![0; width as usize * height as usize * 3];
        unsafe {
            self.gl.read_buffer(glow::BACK);
            self.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            self.gl.read_pixels(
                0,
                0,
                width as i32,
                height as i32,
                glow::RGB,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut bytes)),
            );
            let error = self.gl.get_error();
            if error != glow::NO_ERROR {
                return Err(format!("OpenGL screenshot failed (0x{error:x})"));
            }
        }
        Ok(bytes
            .chunks_exact(width as usize * 3)
            .rev()
            .flat_map(|row| row.chunks_exact(3).map(|rgb| [rgb[0], rgb[1], rgb[2]]))
            .collect())
    }
}

struct Mesh {
    gl: Rc<Context>,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
    count: i32,
}

impl Mesh {
    fn new(gl: &Rc<Context>, attributes: &[i32]) -> Result<Self, String> {
        unsafe {
            let vao = gl.create_vertex_array()?;
            let buffer = gl
                .create_buffer()
                .inspect_err(|_| gl.delete_vertex_array(vao))?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            let stride = attributes.iter().sum::<i32>() * 4;
            let mut offset = 0;
            for (location, &components) in attributes.iter().enumerate() {
                gl.enable_vertex_attrib_array(location as u32);
                gl.vertex_attrib_pointer_f32(
                    location as u32,
                    components,
                    glow::FLOAT,
                    false,
                    stride,
                    offset,
                );
                offset += components * 4;
            }
            Ok(Self {
                gl: gl.clone(),
                vao,
                buffer,
                count: 0,
            })
        }
    }

    fn upload<const COMPONENTS: usize>(&mut self, vertices: &[[f32; COMPONENTS]], usage: u32) {
        unsafe {
            let bytes = std::slice::from_raw_parts(
                vertices.as_ptr().cast(),
                std::mem::size_of_val(vertices),
            );
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            self.gl
                .buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, usage);
        }
        self.count = vertices.len() as i32;
    }

    fn draw(&self, first: i32, count: i32) {
        unsafe {
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl.draw_arrays(glow::TRIANGLES, first, count);
        }
    }
}

impl Drop for Mesh {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_buffer(self.buffer);
        }
    }
}

struct Program {
    gl: Rc<Context>,
    handle: glow::Program,
    uniforms: HashMap<&'static str, glow::UniformLocation>,
}

impl Program {
    fn new(gl: &Rc<Context>, name: &str, vertex: &str, fragment: &str) -> Result<Self, String> {
        unsafe {
            let handle = gl.create_program()?;
            let mut program = Self {
                gl: gl.clone(),
                handle,
                uniforms: HashMap::new(),
            };
            for (kind, source) in [
                (glow::VERTEX_SHADER, vertex),
                (glow::FRAGMENT_SHADER, fragment),
            ] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    let error = gl.get_shader_info_log(shader);
                    gl.delete_shader(shader);
                    return Err(format!("{name} shader: {error}"));
                }
                gl.attach_shader(handle, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(handle);
            if !gl.get_program_link_status(handle) {
                return Err(format!(
                    "{name} program: {}",
                    gl.get_program_info_log(handle)
                ));
            }
            for uniform in [
                "u_viewproj",
                "u_free_camera",
                "u_camera_right",
                "u_camera_up",
                "u_sky_to_world",
                "u_ball",
                "u_eye",
                "u_road",
                "u_gap",
                "u_sides",
                "u_sign",
                "u_shadow",
                "u_ground_top",
                "u_view_width",
                "u_water_flip",
                "u_radius",
                "u_clip_planes",
                "u_scene",
                "u_depth",
                "u_sky",
                "u_spin_sheet",
                "u_ball_frame",
                "u_dark_ball",
                "u_viewport_origin",
                "u_image",
                "u_flip",
                "u_v_scale",
            ] {
                if let Some(location) = gl.get_uniform_location(handle, uniform) {
                    program.uniforms.insert(uniform, location);
                }
            }
            Ok(program)
        }
    }

    fn bind(&self) {
        unsafe { self.gl.use_program(Some(self.handle)) };
    }

    fn vec3(&self, name: &str, value: [f32; 3]) {
        if let Some(location) = self.uniforms.get(name) {
            unsafe { self.gl.uniform_3_f32_slice(Some(location), &value) };
        }
    }

    fn vec2(&self, name: &str, value: [f32; 2]) {
        if let Some(location) = self.uniforms.get(name) {
            unsafe { self.gl.uniform_2_f32_slice(Some(location), &value) };
        }
    }

    fn scalar(&self, name: &str, value: f32) {
        if let Some(location) = self.uniforms.get(name) {
            unsafe { self.gl.uniform_1_f32(Some(location), value) };
        }
    }

    fn integer(&self, name: &str, value: i32) {
        if let Some(location) = self.uniforms.get(name) {
            unsafe { self.gl.uniform_1_i32(Some(location), value) };
        }
    }

    fn matrix(&self, name: &str, value: Mat4) {
        if let Some(location) = self.uniforms.get(name) {
            unsafe {
                self.gl
                    .uniform_matrix_4_f32_slice(Some(location), false, &value.to_cols_array())
            };
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        unsafe { self.gl.delete_program(self.handle) };
    }
}

struct Targets {
    gl: Rc<Context>,
    size: (u32, u32),
    fbo: glow::Framebuffer,
    color: glow::Texture,
    depth: glow::Texture,
}

impl Targets {
    fn new(gl: &Rc<Context>, size: (u32, u32)) -> Result<Self, String> {
        unsafe {
            let fbo = gl.create_framebuffer()?;
            let color = gl
                .create_texture()
                .inspect_err(|_| gl.delete_framebuffer(fbo))?;
            let depth = gl.create_texture().inspect_err(|_| {
                gl.delete_texture(color);
                gl.delete_framebuffer(fbo);
            })?;
            let targets = Self {
                gl: gl.clone(),
                size,
                fbo,
                color,
                depth,
            };
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            for (handle, internal, format, component, filter, attachment) in [
                (
                    color,
                    glow::RGBA8,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::LINEAR,
                    glow::COLOR_ATTACHMENT0,
                ),
                (
                    depth,
                    glow::DEPTH_COMPONENT24,
                    glow::DEPTH_COMPONENT,
                    glow::UNSIGNED_INT,
                    glow::NEAREST,
                    glow::DEPTH_ATTACHMENT,
                ),
            ] {
                gl.bind_texture(glow::TEXTURE_2D, Some(handle));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    internal as i32,
                    size.0 as i32,
                    size.1 as i32,
                    0,
                    format,
                    component,
                    glow::PixelUnpackData::Slice(None),
                );
                for (param, value) in [
                    (glow::TEXTURE_MIN_FILTER, filter),
                    (glow::TEXTURE_MAG_FILTER, filter),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                    (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                ] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, param, value as i32);
                }
                gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    attachment,
                    glow::TEXTURE_2D,
                    Some(handle),
                    0,
                );
            }
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!(
                    "OpenGL color/depth target is incomplete (0x{status:x})"
                ));
            }
            Ok(targets)
        }
    }
}

impl Drop for Targets {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_framebuffer(self.fbo);
            self.gl.delete_texture(self.color);
            self.gl.delete_texture(self.depth);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portrait_stays_centered_and_undistorted() {
        assert_eq!(
            Portrait::fit((480, 640)),
            Some(Portrait {
                origin: (0, 0),
                size: (480, 640)
            })
        );
        assert_eq!(
            Portrait::fit((1920, 1080)),
            Some(Portrait {
                origin: (555, 0),
                size: (810, 1080)
            })
        );
        assert!(Portrait::fit((2, 2)).is_none());
    }
}
