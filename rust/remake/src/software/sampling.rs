use glam::{Vec2, vec2};

use crate::textures::{Image, Sampling};

pub struct Sampler(Vec<Image>);

impl Sampler {
    pub fn new(image: Image) -> Self {
        let mipmapped = matches!(image.sampling, Sampling::Tile | Sampling::Surface);
        let mut levels = vec![image];
        if mipmapped {
            for _ in 0..4 {
                levels.push(downsample(levels.last().unwrap()));
            }
        }
        Self(levels)
    }

    pub fn sample(&self, uv: Vec2, level: usize) -> [u8; 4] {
        let image = &self.0[level.min(self.0.len() - 1)];
        let uv = if matches!(image.sampling, Sampling::Tile) {
            uv - uv.floor()
        } else {
            uv.clamp(Vec2::ZERO, Vec2::ONE)
        };
        let column = ((uv.x * image.width as f32) as usize).min(image.width - 1);
        let row = ((uv.y * image.height as f32) as usize).min(image.height - 1);
        image.pixels[row * image.width + column]
    }

    pub fn blue(&self, uv: Vec2) -> f32 {
        let image = &self.0[0];
        let point = uv * vec2(image.width as f32, image.height as f32) - Vec2::splat(0.5);
        let base = point.floor();
        let fraction = point - base;
        let at = |column_offset: i32, row_offset: i32| {
            let column = (base.x as i32 + column_offset).clamp(0, image.width as i32 - 1) as usize;
            let row = (base.y as i32 + row_offset).clamp(0, image.height as i32 - 1) as usize;
            f32::from(image.pixels[row * image.width + column][2])
        };
        let upper = at(0, 0) * (1.0 - fraction.x) + at(1, 0) * fraction.x;
        let lower = at(0, 1) * (1.0 - fraction.x) + at(1, 1) * fraction.x;
        (upper * (1.0 - fraction.y) + lower * fraction.y) / 255.0
    }
}

fn downsample(image: &Image) -> Image {
    let width = (image.width / 2).max(1);
    let height = (image.height / 2).max(1);
    let mut pixels = Vec::with_capacity(width * height);
    for row in 0..height {
        for column in 0..width {
            let left = column * 2;
            let right = (left + 1).min(image.width - 1);
            let upper = row * 2 * image.width;
            let lower = (row * 2 + 1).min(image.height - 1) * image.width;
            pixels.push(std::array::from_fn(|channel| {
                let sum = u16::from(image.pixels[upper + left][channel])
                    + u16::from(image.pixels[upper + right][channel])
                    + u16::from(image.pixels[lower + left][channel])
                    + u16::from(image.pixels[lower + right][channel]);
                ((sum + 2) / 4) as u8
            }));
        }
    }
    Image {
        width,
        height,
        pixels,
        sampling: image.sampling,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiled_images_repeat_and_mipmaps_average_the_source_colors() {
        let texture = Sampler::new(Image {
            width: 2,
            height: 2,
            pixels: vec![
                [0, 0, 0, 255],
                [60, 0, 0, 255],
                [180, 0, 0, 255],
                [240, 0, 0, 255],
            ],
            sampling: Sampling::Tile,
        });
        assert_eq!(texture.sample(vec2(-0.25, 2.25), 0), [60, 0, 0, 255]);
        assert_eq!(texture.sample(Vec2::ZERO, 1), [120, 0, 0, 255]);
    }
}
