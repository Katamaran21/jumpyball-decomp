use glow::HasContext;
use jumpyball_rust::{
    bitmap::Rgb,
    classic::{HEIGHT, WIDTH},
    game::{Level, Run},
};
use sdl2::{
    EventPump, VideoSubsystem,
    hint::{self, Hint},
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
    surface::Surface,
    video::{FullscreenType, GLContext, GLProfile, SwapInterval, Window},
};

use crate::{
    TITLE,
    render::{Portrait, Renderer},
    software::SoftwareRenderer,
    world::FlightCamera,
};

pub struct Display {
    backend: Backend,
    pub window: Window,
    pub info: String,
    pub vsync: bool,
}

enum Backend {
    OpenGl {
        renderer: Box<Renderer>,
        _context: GLContext,
    },
    Software(Box<SoftwareRenderer>),
}

impl Display {
    pub fn new(video: &VideoSubsystem, hidden: bool, software: bool) -> Result<Self, String> {
        let fallback = if software {
            None
        } else {
            match Self::opengl(video, hidden) {
                Ok(display) => return Ok(display),
                Err(error) => {
                    eprintln!("OpenGL unavailable, switching to the software renderer: {error}");
                    Some(error)
                }
            }
        };
        hint::set_with_priority("SDL_FRAMEBUFFER_ACCELERATION", "0", &Hint::Override);
        let window = make_window(video, hidden, false)?;
        let mut info = format!(
            "Backend: Software\nRenderer: JumpyBall CPU rasterizer\nOpenGL: not used\nResolution: {WIDTH}x{HEIGHT}\n"
        );
        if let Some(error) = fallback {
            info.push_str(&format!("Fallback: {error}\n"));
        }
        Ok(Self {
            backend: Backend::Software(Box::new(SoftwareRenderer::new()?)),
            window,
            info,
            vsync: false,
        })
    }

    fn opengl(video: &VideoSubsystem, hidden: bool) -> Result<Self, String> {
        let attributes = video.gl_attr();
        attributes.set_context_profile(GLProfile::Core);
        attributes.set_context_version(3, 3);
        attributes.set_double_buffer(true);
        let mut window = make_window(video, true, true)?;
        let context = window.gl_create_context()?;
        let gl = unsafe {
            glow::Context::from_loader_function(|name| video.gl_get_proc_address(name).cast())
        };
        let name = unsafe { gl.get_parameter_string(glow::RENDERER) };
        let vendor = unsafe { gl.get_parameter_string(glow::VENDOR) };
        let version = unsafe { gl.get_parameter_string(glow::VERSION) };
        let lowercase = name.to_ascii_lowercase();
        if [
            "llvmpipe",
            "softpipe",
            "software",
            "swiftshader",
            "gdi generic",
            "basic render",
        ]
        .iter()
        .any(|entry| lowercase.contains(entry))
        {
            return Err(format!("{name} is a software OpenGL driver"));
        }
        let mut renderer = Renderer::new(gl)?;
        if let Some(portrait) = Portrait::fit(window.drawable_size()) {
            renderer.prepare(portrait.size)?;
        }
        let vsync = if hidden {
            false
        } else {
            window.show();
            video.gl_set_swap_interval(SwapInterval::VSync).is_ok()
        };
        Ok(Self {
            backend: Backend::OpenGl {
                renderer: Box::new(renderer),
                _context: context,
            },
            window,
            info: format!(
                "Backend: OpenGL\nRenderer: {name}\nVendor: {vendor}\nOpenGL: {version}\n"
            ),
            vsync,
        })
    }

    pub fn set_course(&mut self, level: &Level) {
        match &mut self.backend {
            Backend::OpenGl { renderer, .. } => renderer.set_course(level),
            Backend::Software(renderer) => renderer.set_course(level),
        }
    }

    pub fn size(&self) -> (u32, u32) {
        match &self.backend {
            Backend::OpenGl { .. } => self.window.drawable_size(),
            Backend::Software(_) => self.window.size(),
        }
    }

    pub fn draw(
        &mut self,
        run: Option<&Run>,
        flight: Option<&FlightCamera>,
        overlay: &[u8],
    ) -> Result<(), String> {
        match &mut self.backend {
            Backend::OpenGl { renderer, .. } => {
                renderer.draw(self.window.drawable_size(), run, flight, overlay)
            }
            Backend::Software(renderer) => {
                renderer.draw(run, flight, overlay);
                Ok(())
            }
        }
    }

    pub fn present(&mut self, events: &EventPump) -> Result<(), String> {
        match &mut self.backend {
            Backend::OpenGl { .. } => self.window.gl_swap_window(),
            Backend::Software(renderer) => {
                let mut destination = self.window.surface(events)?;
                let Some(portrait) = Portrait::fit(destination.size()) else {
                    return Ok(());
                };
                if portrait.size != destination.size() {
                    destination.fill_rect(None, Color::BLACK)?;
                }
                let source = Surface::from_data(
                    renderer.frame().as_flattened_mut(),
                    WIDTH as u32,
                    HEIGHT as u32,
                    (WIDTH * 3) as u32,
                    PixelFormatEnum::RGB24,
                )?;
                let rect = Rect::new(
                    portrait.origin.0,
                    portrait.origin.1,
                    portrait.size.0,
                    portrait.size.1,
                );
                source.blit_scaled(None, &mut destination, rect)?;
                destination.update_window()?;
            }
        }
        Ok(())
    }

    pub fn screenshot(&mut self) -> Result<((u32, u32), Vec<Rgb>), String> {
        match &mut self.backend {
            Backend::OpenGl { renderer, .. } => {
                let size = self.window.drawable_size();
                Ok((size, renderer.screenshot(size)?))
            }
            Backend::Software(renderer) => {
                Ok(((WIDTH as u32, HEIGHT as u32), renderer.frame().to_vec()))
            }
        }
    }

    pub fn toggle_fullscreen(&mut self) -> Result<(), String> {
        let mode = if self.window.fullscreen_state() == FullscreenType::Off {
            FullscreenType::Desktop
        } else {
            FullscreenType::Off
        };
        self.window.set_fullscreen(mode)
    }
}

fn make_window(video: &VideoSubsystem, hidden: bool, opengl: bool) -> Result<Window, String> {
    let mut builder = video.window(TITLE, WIDTH as u32 * 2, HEIGHT as u32 * 2);
    builder.position_centered().resizable().allow_highdpi();
    if opengl {
        builder.opengl();
    }
    if hidden {
        builder.hidden();
    }
    let mut window = builder.build().map_err(|error| error.to_string())?;
    window
        .set_minimum_size(WIDTH as u32, HEIGHT as u32)
        .map_err(|error| error.to_string())?;
    Ok(window)
}
