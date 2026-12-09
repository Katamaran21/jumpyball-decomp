#[cfg(feature = "desktop")]
use std::rc::Rc;

#[cfg(feature = "desktop")]
use glow::{Context, HasContext};
use jumpyball_rust::{bitmap::Bitmap, game::Theme};

macro_rules! asset {
    ($number:literal) => {
        include_bytes!(concat!("../../../BITMAP/", $number, ".bmp"))
    };
}

pub const BACKDROP_HEIGHT: usize = 145;

pub struct Art<T> {
    themes: [ThemeArt<T>; 3],
    pub sign: T,
    pub shadow: T,
    pub spin_sheet: T,
}

impl<T> Art<T> {
    pub fn load(mut create: impl FnMut(Image) -> Result<T, String>) -> Result<Self, String> {
        let mut load = |bytes: &[u8], row, height, sampling, color_key| {
            create(Image::decode(bytes, row, height, sampling, color_key)?)
        };
        let mut theme = |sky, road, gap, sides, animated: bool| {
            Ok::<_, String>(ThemeArt {
                sky: load(sky, 0, BACKDROP_HEIGHT, Sampling::Pixel, false)?,
                road: load(road, 0, 100, Sampling::Surface, false)?,
                gaps: [
                    load(gap, 0, 100, Sampling::Tile, false)?,
                    load(gap, usize::from(animated) * 100, 100, Sampling::Tile, false)?,
                ],
                sides: load(sides, 0, 100, Sampling::Tile, false)?,
            })
        };
        Ok(Self {
            themes: [
                theme(asset!(321), asset!(312), asset!(317), asset!(315), true)?,
                theme(asset!(316), asset!(320), asset!(318), asset!(319), true)?,
                theme(asset!(321), asset!(307), asset!(327), asset!(329), false)?,
            ],
            sign: load(asset!(313), 0, 100, Sampling::Pixel, true)?,
            shadow: load(asset!(330), 0, 51, Sampling::Smooth, false)?,
            spin_sheet: load(asset!(310), 0, 70, Sampling::Smooth, false)?,
        })
    }

    pub fn theme(&self, theme: Theme) -> &ThemeArt<T> {
        &self.themes[match theme {
            Theme::Ice => 0,
            Theme::Desert => 1,
            Theme::Grass => 2,
        }]
    }
}

pub struct ThemeArt<T> {
    pub sky: T,
    pub road: T,
    pub gaps: [T; 2],
    pub sides: T,
}

#[derive(Clone, Copy)]
pub enum Sampling {
    Pixel,
    Smooth,
    Surface,
    Tile,
}

pub struct Image {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 4]>,
    pub sampling: Sampling,
}

impl Image {
    fn decode(
        bytes: &[u8],
        row: usize,
        height: usize,
        sampling: Sampling,
        color_key: bool,
    ) -> Result<Self, String> {
        let bitmap = Bitmap::decode(bytes).ok_or("Invalid embedded bitmap")?;
        if row + height > bitmap.height {
            return Err("Texture slice exceeds the original bitmap".into());
        }
        let pixels: Vec<_> = bitmap.pixels[row * bitmap.width..(row + height) * bitmap.width]
            .iter()
            .map(|&[red, green, blue]| {
                let alpha = if color_key && [red >> 3, green >> 2, blue >> 3] == [16, 0, 16] {
                    0
                } else {
                    255
                };
                [red, green, blue, alpha]
            })
            .collect();
        Ok(Self {
            width: bitmap.width,
            height,
            pixels,
            sampling,
        })
    }
}

#[cfg(feature = "desktop")]
pub struct Texture {
    gl: Rc<Context>,
    handle: glow::Texture,
    width: i32,
    height: i32,
}

#[cfg(feature = "desktop")]
impl Texture {
    pub fn upload(gl: &Rc<Context>, image: Image) -> Result<Self, String> {
        Self::new(
            gl,
            image.width as i32,
            image.height as i32,
            image.sampling,
            Some(image.pixels.as_flattened()),
        )
    }

    pub fn pixel_buffer(gl: &Rc<Context>, width: i32, height: i32) -> Result<Self, String> {
        Self::new(gl, width, height, Sampling::Pixel, None)
    }

    fn new(
        gl: &Rc<Context>,
        width: i32,
        height: i32,
        sampling: Sampling,
        rgba: Option<&[u8]>,
    ) -> Result<Self, String> {
        let handle = unsafe { gl.create_texture()? };
        let texture = Self {
            gl: gl.clone(),
            handle,
            width,
            height,
        };
        texture.bind(0);
        let min = match sampling {
            Sampling::Pixel => glow::NEAREST,
            Sampling::Smooth => glow::LINEAR,
            Sampling::Surface | Sampling::Tile => glow::LINEAR_MIPMAP_LINEAR,
        };
        let mag = if matches!(sampling, Sampling::Pixel) {
            glow::NEAREST
        } else {
            glow::LINEAR
        };
        let wrap = if matches!(sampling, Sampling::Tile) {
            glow::REPEAT
        } else {
            glow::CLAMP_TO_EDGE
        };
        unsafe {
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                width,
                height,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(rgba),
            );
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, min),
                (glow::TEXTURE_MAG_FILTER, mag),
                (glow::TEXTURE_WRAP_S, wrap),
                (glow::TEXTURE_WRAP_T, wrap),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            if matches!(sampling, Sampling::Surface | Sampling::Tile) {
                gl.generate_mipmap(glow::TEXTURE_2D);
                let extensions = gl.supported_extensions();
                if extensions.contains("GL_EXT_texture_filter_anisotropic")
                    || extensions.contains("GL_ARB_texture_filter_anisotropic")
                {
                    let limit = gl.get_parameter_f32(glow::MAX_TEXTURE_MAX_ANISOTROPY);
                    gl.tex_parameter_f32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_MAX_ANISOTROPY,
                        limit.min(12.0),
                    );
                }
            }
        }
        Ok(texture)
    }

    pub fn bind(&self, unit: u32) {
        unsafe {
            self.gl.active_texture(glow::TEXTURE0 + unit);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.handle));
        }
    }

    pub fn write_rgba(&self, rgba: &[u8]) {
        assert_eq!(rgba.len(), self.width as usize * self.height as usize * 4);
        self.bind(0);
        unsafe {
            self.gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                self.width,
                self.height,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(rgba)),
            );
        }
    }
}

#[cfg(feature = "desktop")]
impl Drop for Texture {
    fn drop(&mut self) {
        unsafe { self.gl.delete_texture(self.handle) };
    }
}
