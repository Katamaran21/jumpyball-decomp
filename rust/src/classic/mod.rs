mod frame;
mod menu;

pub use frame::{Frame, HEIGHT, WIDTH};
pub use menu::{Action, Menu, MenuArt};

use crate::{
    bitmap::Rgb,
    game::{COLUMNS, Run, Theme, Tile},
};
use frame::{Font, PURPLE, Paint, Scale, Sprite};

macro_rules! sprite {
    ($resource:literal) => {
        Sprite::load(include_bytes!(concat!(
            "../../../BITMAP/",
            $resource,
            ".bmp"
        )))
    };
}

pub struct Classic {
    pub frame: Frame,
    menu: menu::MenuArt,
    themes: [TrackArt; 3],
    scale: Scale,
    ball: Sprite,
    shadow: Sprite,
    sign: Sprite,
    timer: Timer,
}

struct TrackArt {
    backdrop: Sprite,
    sides: Sprite,
    gaps: Sprite,
    road: Sprite,
    grass: bool,
    tint: Rgb,
}

impl Classic {
    pub fn new() -> Self {
        Self {
            frame: Frame::new(),
            menu: menu::MenuArt::new("Classic Rust port"),
            themes: [
                TrackArt {
                    backdrop: sprite!(321),
                    sides: sprite!(315),
                    gaps: sprite!(317),
                    road: sprite!(312),
                    grass: false,
                    tint: [0; 3],
                },
                TrackArt {
                    backdrop: sprite!(316),
                    sides: sprite!(319),
                    gaps: sprite!(318),
                    road: sprite!(320),
                    grass: false,
                    tint: [250; 3],
                },
                TrackArt {
                    backdrop: sprite!(321),
                    sides: sprite!(329),
                    gaps: sprite!(327),
                    road: sprite!(307),
                    grass: true,
                    tint: [250; 3],
                },
            ],
            scale: Scale::new(),
            ball: sprite!(310),
            shadow: sprite!(330),
            sign: sprite!(313),
            timer: Timer::new(),
        }
    }

    pub fn draw(&mut self, menu: &Menu, run: Option<&Run>) {
        self.frame.pixels.fill(0);
        let Some(run) = run else {
            self.menu.draw(&mut self.frame, menu);
            return;
        };
        let art = &self.themes[match run.level.theme {
            Theme::Ice => 0,
            Theme::Desert => 1,
            Theme::Grass => 2,
        }];
        let frame = &mut self.frame;
        frame.blit(&art.backdrop, [0, 0, WIDTH, HEIGHT], [0, 0], Paint::Copy);
        let camera_row = run.player.row as i32;
        let offset = run.player.row.fract();
        for row in (0..=17).rev() {
            let near = projection(row as f32 - offset);
            let far = projection((row + 1) as f32 - if row == 17 { 0.0 } else { offset });
            let shift = run.player.x;
            let edges = |depth| [edge(shift, depth), edge(shift + COLUMNS as f32, depth)];
            let near_edges = edges(near);
            let far_edges = edges(far);
            let y_far = (HEIGHT as f32 - far) as i32;
            let y_near = (HEIGHT as f32 - near) as i32;
            let height = y_near - y_far;
            if height < 1 {
                continue;
            }
            let animated = !art.grass && run.animation_ms() % 250 > 125;
            let fade = if art.grass || row < 10 {
                0
            } else {
                (row as u32 - 9) * 5
            };
            let paint = Paint::Fade(fade);
            let slope =
                |index: usize| (near_edges[index] - far_edges[index]) as f32 / height as f32;
            let [slope_left, slope_right] = [slope(0), slope(1)];
            let mut left = far_edges[0] as f32;
            let mut right = far_edges[1] as f32;
            let end = y_near + if row == 0 { 300 } else { 0 };
            for y in y_far..end.min(HEIGHT) {
                let step = self.scale.row(height, y - y_far);
                let side_step = if fade == 0 {
                    step
                } else {
                    fade as i32 + y - y_far
                };
                let side_row = if animated { 100 - side_step } else { side_step };
                if fade == 0 {
                    frame.blit(&art.sides, [0, y, WIDTH, 1], [0, side_row], Paint::Copy);
                }
                let left_px = left as i32;
                let right_px = right as i32;
                frame.blit(
                    &art.sides,
                    [0, y, left_px, 1],
                    [(400.0 - left) as i32, side_row],
                    paint,
                );
                frame.blit(
                    &art.sides,
                    [right_px, y, WIDTH - right_px + 1, 1],
                    [0, side_row],
                    paint,
                );

                let width = (right - left) as i32;
                for col in 0..COLUMNS as i32 {
                    let solid = run.level.tile(camera_row + row, col) != Tile::Gap;
                    let (start, span) = if art.grass {
                        let span = width as f32 / COLUMNS as f32;
                        (
                            (left_px as f32 + col as f32 * span - 1.0) as i32,
                            (span + 2.0) as i32,
                        )
                    } else {
                        let start = col * width / COLUMNS as i32;
                        let next = (col + 1) * width / COLUMNS as i32;
                        let overlap = i32::from(solid && fade == 0);
                        (left_px + start - overlap, next - start + 1 + overlap)
                    };
                    let sprite = if solid { &art.road } else { &art.gaps };
                    let tile_row = step + if !solid && animated { 100 } else { 0 };
                    frame.tile_span(sprite, [start, y, span], tile_row, paint, &self.scale);
                }
                left += slope_left;
                right += slope_right;
            }
            if art.grass && camera_row + row == 4 {
                let span = (right - left) / COLUMNS as f32;
                frame.scaled(
                    &self.sign,
                    [
                        (left + 4.0 * span) as i32,
                        (y_near as f32 - span + 1.0) as i32,
                        (span * 2.0 + 1.0) as i32,
                        (span + 1.0) as i32,
                    ],
                    Paint::Key(PURPLE),
                );
            }
        }
        let base_y = 210.0 + 0.5 * run.player.velocity_z;
        if run.player.y >= 0.0 {
            let y = (base_y + run.player.y * 6.0 + 40.0) as i32;
            frame.blit(&self.shadow, [83, y, 74, 48], [0, 0], Paint::Mask([0; 3]));
        }
        let ball_y = (base_y - 66.0 * run.player.y) as i32;
        frame.blit(
            &self.ball,
            [85, ball_y, 69, 69],
            [run.player.spin / 32 % 9 * 70, 0],
            Paint::Mask(art.tint),
        );
        self.timer.draw(frame, run, art.tint);
    }
}

pub struct Timer(Font);

impl Timer {
    pub fn new() -> Self {
        Self(Font::new(include_bytes!("../../../BITMAP/332.bmp"), true))
    }

    pub fn draw(&self, frame: &mut Frame, run: &Run, tint: Rgb) {
        let camera_row = run.player.row as i32;
        let seconds = run.elapsed_secs();
        self.0
            .text(frame, [5, 5], &format!("{:03}", camera_row % 1000), 0, tint);
        self.0.text(
            frame,
            [183, 5],
            &format!("{:02}", seconds / 60 % 100),
            2,
            tint,
        );
        self.0.text(frame, [188, 5], ":", 1, tint);
        self.0
            .text(frame, [193, 5], &format!("{:02}", seconds % 60), 0, tint);
    }

    pub fn notice(&self, frame: &mut Frame, text: &str, tint: Rgb) {
        self.0.text(frame, [WIDTH / 2, 36], text, 1, tint);
    }
}

fn projection(distance: f32) -> f32 {
    (distance * 70.0) / (distance * 60.0 + 100.0) * 163.0
}

fn edge(column: f32, projected: f32) -> i32 {
    let full = (column - 8.0) * 140.0 + WIDTH as f32 / 2.0;
    let far = (column - 8.0) * 4.0 + WIDTH as f32 / 2.0;
    ((full + (far - full) / 172.0 * projected) as f64 - 0.5) as i32 + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Controls, LEVELS};

    #[test]
    fn renders_distinct_menu_and_three_moving_tracks() {
        let mut classic = Classic::new();
        let menu = Menu::default();
        classic.draw(&menu, None);
        let menu_frame = classic.frame.pixels.clone();
        assert!(menu_frame.iter().filter(|&&pixel| pixel != 0).count() > 40_000);
        let mut previous = menu_frame;
        for index in 0..LEVELS {
            let mut run = Run::new(index, true);
            classic.draw(&menu, Some(&run));
            assert_ne!(classic.frame.pixels, previous);
            let initial = classic.frame.pixels.clone();
            for _ in 0..420 {
                run.step(Controls {
                    up: true,
                    ..Controls::default()
                });
            }
            classic.draw(&menu, Some(&run));
            assert_ne!(classic.frame.pixels, initial);
            assert!(
                classic
                    .frame
                    .pixels
                    .iter()
                    .filter(|&&pixel| pixel != 0)
                    .count()
                    > 40_000
            );
            previous.clone_from(&classic.frame.pixels);
        }
    }
}
