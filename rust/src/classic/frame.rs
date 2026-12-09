use crate::bitmap::{Bitmap, Rgb};

pub const WIDTH: i32 = 240;
pub const HEIGHT: i32 = 320;
pub const PURPLE: u16 = 0x8010;

pub fn pack([red, green, blue]: Rgb) -> u16 {
    (u16::from(red & 248) << 8) | (u16::from(green & 252) << 3) | (u16::from(blue) >> 3)
}

fn unpack(pixel: u16) -> Rgb {
    [
        (pixel >> 8) as u8 & 248,
        (pixel >> 3) as u8 & 252,
        (pixel << 3) as u8,
    ]
}

pub struct Sprite {
    pub width: i32,
    pub height: i32,
    pixels: Vec<u16>,
}

impl Sprite {
    pub fn load(bytes: &[u8]) -> Self {
        let bitmap = Bitmap::decode(bytes).expect("invalid embedded sprite bitmap");
        Self {
            width: bitmap.width as i32,
            height: bitmap.height as i32,
            pixels: bitmap.pixels.into_iter().map(pack).collect(),
        }
    }

    fn get(&self, col: i32, row: i32) -> u16 {
        self.pixels[(row * self.width + col) as usize]
    }
}

#[derive(Clone, Copy)]
pub enum Paint {
    Copy,
    Key(u16),
    Fade(u32),
    Mask(Rgb),
}

impl Paint {
    fn pixel(self, source: u16, dest: u16) -> u16 {
        let mixed = |colors: Rgb, weight: u32, denom: u32| {
            let base = unpack(dest);
            let [red, green, blue] = std::array::from_fn(|channel| {
                ((u32::from(colors[channel]) * weight
                    + u32::from(base[channel]) * (denom - weight))
                    / denom) as u8
            });
            pack([red, green & 248, blue])
        };
        match self {
            Self::Copy => source,
            Self::Key(key) => {
                if source == key {
                    dest
                } else {
                    source
                }
            }
            Self::Fade(0) => source,
            Self::Fade(amount) => mixed(unpack(source), 100 - amount, 100),
            Self::Mask(tint) => mixed(tint, u32::from(source & 31) << 3, 255),
        }
    }
}

pub struct Frame {
    pub pixels: Vec<u16>,
}

impl Frame {
    pub fn new() -> Self {
        Self {
            pixels: vec![0; (WIDTH * HEIGHT) as usize],
        }
    }

    pub fn rgb(&self) -> Vec<Rgb> {
        self.rgb_pixels().collect()
    }

    pub fn rgb_pixels(&self) -> impl Iterator<Item = Rgb> + '_ {
        self.pixels.iter().copied().map(|pixel| {
            let [red, green, blue] = unpack(pixel);
            [red | red >> 5, green | green >> 6, blue | blue >> 5]
        })
    }

    pub fn fill_rect(&mut self, [x, y, width, height]: [i32; 4], color: Rgb) {
        let start = x.max(0);
        let end = (x + width).min(WIDTH);
        if start < end {
            let color = pack(color);
            for row in y.max(0)..(y + height).min(HEIGHT) {
                self.pixels[(row * WIDTH + start) as usize..(row * WIDTH + end) as usize]
                    .fill(color);
            }
        }
    }

    pub fn blit(
        &mut self,
        sprite: &Sprite,
        [x, y, width, height]: [i32; 4],
        [sx, sy]: [i32; 2],
        paint: Paint,
    ) {
        if sx < 0 || sy < 0 {
            return;
        }
        let start_x = x.max(0);
        let end_x = WIDTH.min(x + width.min(sprite.width - sx));
        if start_x >= end_x {
            return;
        }
        for row in y.max(0)..HEIGHT.min(y + height.min(sprite.height - sy)) {
            let dest =
                &mut self.pixels[(row * WIDTH + start_x) as usize..(row * WIDTH + end_x) as usize];
            let start = ((row + sy - y) * sprite.width + sx + start_x - x) as usize;
            let source = &sprite.pixels[start..][..dest.len()];
            if matches!(paint, Paint::Copy) {
                dest.copy_from_slice(source);
            } else {
                for (pixel, &source) in dest.iter_mut().zip(source) {
                    *pixel = paint.pixel(source, *pixel);
                }
            }
        }
    }

    pub fn tile_span(
        &mut self,
        sprite: &Sprite,
        [x, y, width]: [i32; 3],
        row: i32,
        paint: Paint,
        scale: &Scale,
    ) {
        if !(0..HEIGHT).contains(&y) || !(1..sprite.height).contains(&row) || width < 1 {
            return;
        }
        let texels = scale.texels.get(width as usize);
        for col in x.max(0)..(x + width).min(WIDTH) {
            let offset = col - x;
            let tx = texels.map_or(offset * 100 / width, |table| {
                i32::from(table[offset as usize])
            });
            let pixel = &mut self.pixels[(y * WIDTH + col) as usize];
            *pixel = paint.pixel(sprite.get(tx.min(sprite.width - 1), row), *pixel);
        }
    }

    pub fn scaled(&mut self, sprite: &Sprite, [x, y, width, height]: [i32; 4], paint: Paint) {
        if width < 1 || height < 1 {
            return;
        }
        for row in y.max(0)..(y + height).min(HEIGHT) {
            for col in x.max(0)..(x + width).min(WIDTH) {
                let source = sprite.get(
                    (col - x) * sprite.width / width,
                    (row - y) * sprite.height / height,
                );
                let pixel = &mut self.pixels[(row * WIDTH + col) as usize];
                *pixel = paint.pixel(source, *pixel);
            }
        }
    }
}

pub struct Scale {
    texels: Vec<Vec<u8>>,
    vertical: Vec<Vec<i32>>,
}

impl Scale {
    pub fn new() -> Self {
        let steps: Vec<_> = (0..200)
            .map(|width| {
                let mut acc = 0.0;
                let step = 100.0f32 / width as f32;
                (0..width)
                    .map(|_| {
                        acc += step;
                        acc as i32 - (acc - step) as i32
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let texels = (0..512)
            .map(|width| {
                let (row, hold) = if width > 100 {
                    (100 + width % 100, width / 100 - 1)
                } else {
                    (width, 0)
                };
                let mut held = hold;
                let mut index = 0;
                let mut texel = 0;
                (0..width)
                    .map(|_| {
                        let sample = texel.min(99) as u8;
                        if held < hold {
                            held += 1;
                        } else {
                            let step = steps[row].get(index).copied().unwrap_or_default();
                            index += 1;
                            texel += step;
                            if step == 1 {
                                held = 0;
                            }
                        }
                        sample
                    })
                    .collect()
            })
            .collect();
        let vertical = (0..299)
            .map(|height| {
                let mut acc = 0.0;
                let step = 100.0f32 / height as f32;
                (0..height)
                    .map(|_| {
                        acc += step;
                        (acc as i32).max(1)
                    })
                    .collect()
            })
            .collect();
        Self { texels, vertical }
    }

    pub fn row(&self, height: i32, scanline: i32) -> i32 {
        let height = height + 2;
        self.vertical.get(height as usize).map_or_else(
            || {
                if scanline < height {
                    (100 * (scanline + 1) / height).max(1)
                } else {
                    0
                }
            },
            |rows| rows.get(scanline as usize).copied().unwrap_or_default(),
        )
    }
}

pub struct Font {
    sprite: Sprite,
    glyphs: [(i32, i32); 128],
}

impl Font {
    pub fn new(bytes: &[u8], large: bool) -> Self {
        let sprite = Sprite::load(bytes);
        let mut glyphs = [(0, 0); 128];
        if large {
            let mut index = 32;
            let mut prev_gap = false;
            for col in 0..sprite.width {
                let gap = (0..sprite.height).all(|row| sprite.get(col, row) == 0);
                if gap && !prev_gap && index < glyphs.len() {
                    glyphs[index].0 = col;
                    glyphs[index - 1].1 = col - glyphs[index - 1].0 + 1;
                    index += 1;
                }
                prev_gap = gap;
            }
        } else {
            let marks: Vec<_> = (0..0x4ba.min(sprite.width))
                .filter(|&col| sprite.get(col, 0) == 0xf81f)
                .collect();
            for (glyph, mark) in glyphs[33..].iter_mut().zip(marks.chunks_exact(2)) {
                *glyph = (mark[0] + 1, mark[1] - mark[0] - 1);
            }
        }
        glyphs[32].1 = 5;
        Self { sprite, glyphs }
    }

    pub fn text(&self, frame: &mut Frame, [x, y]: [i32; 2], text: &str, align: i32, tint: Rgb) {
        let width = text.bytes().map(|byte| self.glyph(byte).1).sum::<i32>();
        let mut pen = x - width * align / 2;
        for byte in text.bytes() {
            let (col, width) = self.glyph(byte);
            if byte != b' ' {
                frame.blit(
                    &self.sprite,
                    [pen, y, width, self.sprite.height],
                    [col, 0],
                    Paint::Mask(tint),
                );
            }
            pen += width;
        }
    }

    fn glyph(&self, byte: u8) -> (i32, i32) {
        self.glyphs
            .get(usize::from(byte))
            .copied()
            .unwrap_or_default()
    }
}
