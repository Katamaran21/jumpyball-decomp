use std::{io, path::Path};

pub type Rgb = [u8; 3];

pub struct Bitmap {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Rgb>,
}

impl Bitmap {
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let read_u16 = |offset: usize| {
            Some(u16::from_le_bytes(
                bytes.get(offset..offset + 2)?.try_into().ok()?,
            ))
        };
        let read_u32 = |offset: usize| {
            Some(u32::from_le_bytes(
                bytes.get(offset..offset + 4)?.try_into().ok()?,
            ))
        };
        if !bytes.starts_with(b"BM") || read_u16(26)? != 1 || read_u32(30)? != 0 {
            return None;
        }
        let data = read_u32(10)? as usize;
        let header = read_u32(14)? as usize;
        let width = usize::try_from(read_u32(18)? as i32).ok()?;
        let signed_height = read_u32(22)? as i32;
        let height = signed_height.unsigned_abs() as usize;
        let bpp = read_u16(28)? as usize;
        let palette_start = 14usize.checked_add(header)?;
        if header < 40 || width == 0 || height == 0 || data < palette_start {
            return None;
        }
        let palette = bytes.get(palette_start..data)?;
        if !matches!(bpp, 1 | 4 | 8 | 24 | 32) {
            return None;
        }
        let stride = width.checked_mul(bpp)?.checked_add(31)? / 32 * 4;
        let bitmap = bytes.get(data..data.checked_add(height.checked_mul(stride)?)?)?;
        let mut pixels = Vec::with_capacity(width.checked_mul(height)?);
        for row in 0..height {
            let row_index = if signed_height < 0 {
                row
            } else {
                height - 1 - row
            };
            let line = &bitmap[row_index * stride..][..stride];
            for col in 0..width {
                let bgr = if bpp >= 24 {
                    &line[col * (bpp / 8)..]
                } else {
                    let index = match bpp {
                        1 => (line[col / 8] >> (7 - col % 8)) & 1,
                        4 => (line[col / 2] >> (4 * (1 - col % 2))) & 15,
                        _ => line[col],
                    };
                    palette.get(usize::from(index) * 4..)?.get(..4)?
                };
                pixels.push([bgr[2], bgr[1], bgr[0]]);
            }
        }
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn get(&self, col: usize, row: usize) -> Rgb {
        self.pixels[row * self.width + col]
    }
}

pub fn save_rgb(path: &Path, width: usize, height: usize, pixels: &[Rgb]) -> io::Result<()> {
    let stride = (width * 3 + 3) & !3;
    let data_len = stride * height;
    let mut bytes = Vec::with_capacity(54 + data_len);
    bytes.extend_from_slice(b"BM");
    for field in [54 + data_len, 0, 54, 40, width, height] {
        bytes.extend_from_slice(&(field as u32).to_le_bytes());
    }
    bytes.extend_from_slice(&[1, 0, 24, 0]);
    for field in [0, data_len, 0, 0, 0, 0] {
        bytes.extend_from_slice(&(field as u32).to_le_bytes());
    }
    for row in pixels.chunks_exact(width).rev() {
        for &[red, green, blue] in row {
            bytes.extend_from_slice(&[blue, green, red]);
        }
        bytes.extend_from_slice(&[0; 3][..stride - width * 3]);
    }
    std::fs::write(path, bytes)
}
