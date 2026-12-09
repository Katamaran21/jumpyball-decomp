use jumpyball_rust::{
    bitmap::Rgb,
    classic::{Frame, HEIGHT, Menu, MenuArt, Timer, WIDTH},
    game::{Run, Theme},
};

use crate::practice::{Cheat, Practice};

const MENU_PANEL: [i32; 4] = [18, 91, 204, 142];
const FLIGHT_PANEL: [i32; 4] = [16, 263, 208, 48];
const INK: Rgb = [248, 248, 248];

pub struct Ui {
    frame: Frame,
    menu: MenuArt,
    timer: Timer,
    pixels: Vec<u8>,
}

impl Ui {
    pub fn new() -> Self {
        Self {
            frame: Frame::new(),
            menu: MenuArt::new("JumpyBall 3D"),
            timer: Timer::new(),
            pixels: Vec::with_capacity((WIDTH * HEIGHT * 4) as usize),
        }
    }

    pub fn draw(
        &mut self,
        menu: &Menu,
        run: Option<&Run>,
        paused: bool,
        practice: &Practice,
    ) -> &[u8] {
        self.frame.pixels.fill(0);
        self.pixels.clear();
        if let Some(run) = run {
            let tint = if run.level.theme == Theme::Ice {
                0
            } else {
                250
            };
            self.timer.draw(&mut self.frame, run, [255; 3]);
            if paused && !practice.active() {
                self.timer.notice(&mut self.frame, "PAUSED", [255; 3]);
            }
            for &pixel in &self.frame.pixels {
                let coverage = ((pixel & 31) as u8) << 3;
                self.pixels.extend([tint, tint, tint, coverage]);
            }
            if let Some(selected) = practice.menu {
                self.cheat_menu(run, selected, practice.flight.is_some());
            } else if practice.flying() {
                self.flight_hint();
            }
        } else {
            self.menu.draw(&mut self.frame, menu);
            for [red, green, blue] in self.frame.rgb_pixels() {
                self.pixels.extend([red, green, blue, 255]);
            }
        }
        &self.pixels
    }

    fn cheat_menu(&mut self, run: &Run, selected: Cheat, flying: bool) {
        self.panel(MENU_PANEL);
        self.label([WIDTH / 2, 100], "CHEAT MENU", 1, INK);
        let checkpoint_available = run.next_checkpoint().is_some();
        for (index, item) in Cheat::ITEMS.into_iter().enumerate() {
            let row = 117 + index as i32 * 23;
            let (name, status) = match item {
                Cheat::FreeCamera => ("Free camera", if flying { "ON" } else { "OFF" }),
                Cheat::AirJumps => ("Air jumps", if run.air_jumps { "ON" } else { "OFF" }),
                Cheat::NextCheckpoint if !checkpoint_available => ("No next checkpoint", ""),
                Cheat::NextCheckpoint => ("Next checkpoint", ""),
                Cheat::Close => ("Close", ""),
            };
            let background = if item == selected {
                [56, 104, 152]
            } else {
                [24, 40, 64]
            };
            self.frame.fill_rect([28, row, 184, 20], background);
            let tint = if item == Cheat::NextCheckpoint && !checkpoint_available {
                [152, 168, 184]
            } else {
                INK
            };
            self.label([36, row + 3], name, 0, tint);
            self.label([203, row + 3], status, 2, tint);
        }
        self.label([WIDTH / 2, 215], "Enter: select   Esc: back", 1, INK);
        self.copy_panel(MENU_PANEL);
    }

    fn flight_hint(&mut self) {
        self.panel(FLIGHT_PANEL);
        self.label([WIDTH / 2, 266], "FREE CAMERA", 1, INK);
        self.label([WIDTH / 2, 280], "WASD + mouse   Space/Ctrl", 1, INK);
        self.label([WIDTH / 2, 294], "Shift: boost   Esc: return", 1, INK);
        self.copy_panel(FLIGHT_PANEL);
    }

    fn label(&mut self, position: [i32; 2], text: &str, align: i32, tint: Rgb) {
        self.menu
            .label(&mut self.frame, position, text, align, tint);
    }

    fn panel(&mut self, [x, y, width, height]: [i32; 4]) {
        self.frame.fill_rect([x, y, width, height], [128, 168, 200]);
        self.frame
            .fill_rect([x + 1, y + 1, width - 2, height - 2], [32, 56, 80]);
    }

    fn copy_panel(&mut self, [x, y, width, height]: [i32; 4]) {
        let width = width as usize;
        for row in y..y + height {
            let start = (row * WIDTH + x) as usize;
            for (pixel, color) in self.pixels[start * 4..][..width * 4]
                .chunks_exact_mut(4)
                .zip(self.frame.rgb_pixels().skip(start).take(width))
            {
                pixel.copy_from_slice(&[color[0], color[1], color[2], 255]);
            }
        }
    }
}
