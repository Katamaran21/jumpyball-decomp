use std::{cell::RefCell, sync::OnceLock};

use glam::{Vec2, Vec3};
use jumpyball_rust::{
    classic::{Action, Menu},
    game::{Controls, LEVELS, Run, STEP_SECONDS},
};
use xmrs::core::module::Module;
use xmrsplayer::prelude::XmrsPlayer;

use crate::{
    practice::{Command, Practice},
    software::SoftwareRenderer,
    ui::Ui,
};

const LEFT: u32 = 0;
const RIGHT: u32 = 1;
const UP: u32 = 2;
const DOWN: u32 = 3;
const JUMP: u32 = 4;
const CONFIRM: u32 = 5;
const BACK: u32 = 6;
const CHEATS: u32 = 7;
const FLIGHT: u32 = 8;
const PAUSE: u32 = 9;
const RESTART: u32 = 10;
const MUTE: u32 = 11;
const DESCEND: u32 = 12;
const BOOST: u32 = 13;
const AUDIO_FRAMES: usize = 2048;
const GAINS: [f32; 3] = [0.3125, 0.625, 0.875];
const MUSIC: [&[u8]; 3] = [
    include_bytes!("../../../Musics/mainmenu.tkm"),
    include_bytes!("../../../Musics/music1.tkm"),
    include_bytes!("../../../Musics/music2.tkm"),
];
static MODULES: OnceLock<Option<[Module; 3]>> = OnceLock::new();

thread_local! {
    static GAME: RefCell<Option<BrowserGame>> = const { RefCell::new(None) };
}

struct BrowserGame {
    renderer: SoftwareRenderer,
    ui: Ui,
    menu: Menu,
    run: Option<Run>,
    practice: Practice,
    paused: bool,
    help: bool,
    muted: bool,
    jump: bool,
    debt: f32,
    held: u32,
    blocked: u32,
    sounds: u32,
    track: usize,
    next_track: usize,
    rate: u32,
    music: Option<XmrsPlayer<'static>>,
    samples: Vec<f32>,
}

impl BrowserGame {
    fn new(level: u32) -> Result<Self, String> {
        let mut game = Self {
            renderer: SoftwareRenderer::new()?,
            ui: Ui::new(),
            menu: Menu::default(),
            run: None,
            practice: Practice::default(),
            paused: false,
            help: false,
            muted: false,
            jump: false,
            debt: 0.0,
            held: 0,
            blocked: 0,
            sounds: 0,
            track: 0,
            next_track: 1,
            rate: 0,
            music: None,
            samples: vec![0.0; AUDIO_FRAMES * 2],
        };
        game.menu.unlock_all();
        if (1..=LEVELS as u32).contains(&level) {
            let index = level as usize - 1;
            game.menu.direct_level(index);
            game.start(index);
        }
        Ok(game)
    }

    fn start(&mut self, index: usize) {
        let run = Run::new(index, self.menu.auto_jump);
        self.renderer.set_course(&run.level);
        self.run = Some(run);
        self.practice = Practice::default();
        self.paused = false;
        self.jump = false;
        self.debt = 0.0;
        self.set_track(self.next_track);
        self.next_track = 3 - self.next_track;
    }

    fn set_track(&mut self, index: usize) {
        self.track = index;
        if self.rate != 0 {
            let modules = MODULES.get_or_init(|| {
                let load = |index: usize| Module::load_mod(MUSIC[index]).ok();
                Some([load(0)?, load(1)?, load(2)?])
            });
            self.music = modules
                .as_ref()
                .map(|modules| XmrsPlayer::new(&modules[index], self.rate, 0));
        }
    }

    fn key(&mut self, key: u32) {
        if key == MUTE {
            self.muted = !self.muted;
            return;
        }
        if self.help {
            self.help = false;
            return;
        }
        if let Some(run) = &mut self.run {
            let command = match key {
                CHEATS => Command::Cheats,
                FLIGHT => Command::Flight,
                UP => Command::Up,
                DOWN => Command::Down,
                BACK => Command::Back,
                CONFIRM | JUMP => Command::Confirm,
                _ => Command::Other,
            };
            if self.practice.command(command, run) {
                self.jump = false;
                self.debt = 0.0;
                if !self.practice.active() {
                    self.blocked |= self.held;
                }
            } else {
                match key {
                    BACK | CONFIRM => {
                        self.run = None;
                        self.set_track(0);
                    }
                    JUMP if !self.paused => self.jump = true,
                    PAUSE => {
                        self.paused = !self.paused;
                        self.debt = 0.0;
                        self.jump = false;
                    }
                    RESTART => {
                        self.run = Some(Run::new(run.level.index, self.menu.auto_jump));
                        self.paused = false;
                        self.debt = 0.0;
                        self.jump = false;
                    }
                    _ => {}
                }
            }
            return;
        }
        let action = match key {
            RIGHT | JUMP | CONFIRM => self.menu.confirm(),
            UP | DOWN => {
                self.menu.scroll(key == DOWN);
                Action::None
            }
            LEFT | BACK => {
                self.menu.back(key == LEFT);
                Action::None
            }
            _ => return,
        };
        self.sounds |= 2;
        match action {
            Action::Start(index) => self.start(index),
            Action::Configure => self.help = true,
            Action::Quit => {
                self.menu = Menu::default();
                self.menu.unlock_all();
            }
            Action::None => {}
        }
    }

    fn frame(&mut self, seconds: f32, held: u32, look: Vec2) -> *const u8 {
        let seconds = if seconds.is_finite() {
            seconds.clamp(0.0, 0.1)
        } else {
            0.0
        };
        self.held = held;
        self.blocked &= held;
        let pressed = |key: u32| held & (1 << key) != 0;
        if self.practice.flying()
            && let Some(camera) = &mut self.practice.flight
        {
            let axis = |forward, backward| {
                (i32::from(pressed(forward)) - i32::from(pressed(backward))) as f32
            };
            let look = if look.is_finite() { look } else { Vec2::ZERO };
            camera.update(
                look,
                Vec3::new(axis(RIGHT, LEFT), axis(JUMP, DESCEND), axis(UP, DOWN)),
                pressed(BOOST),
                seconds,
            );
        }
        if !self.paused && !self.practice.active() && self.run.is_some() {
            self.debt += seconds;
            let available = |key: u32| pressed(key) && self.blocked & (1 << key) == 0;
            while self.debt >= STEP_SECONDS {
                self.debt -= STEP_SECONDS;
                let Some(run) = &mut self.run else {
                    break;
                };
                let events = run.step(Controls {
                    left: available(LEFT),
                    right: available(RIGHT),
                    up: available(UP),
                    down: available(DOWN),
                    jump: std::mem::take(&mut self.jump),
                });
                if events.landed {
                    self.sounds |= 1;
                }
                if events.finished {
                    self.menu.cleared(run.level.index);
                    self.run = None;
                    self.set_track(0);
                    break;
                }
            }
        } else {
            self.debt = 0.0;
        }
        let overlay = self
            .ui
            .draw(&self.menu, self.run.as_ref(), self.paused, &self.practice);
        self.renderer
            .draw(self.run.as_ref(), self.practice.flight.as_ref(), overlay);
        self.renderer.frame().as_flattened().as_ptr()
    }
}

fn game<R: Default>(call: impl FnOnce(&mut BrowserGame) -> R) -> R {
    GAME.with(|slot| slot.borrow_mut().as_mut().map(call).unwrap_or_default())
}

#[unsafe(no_mangle)]
pub extern "C" fn jb_start(level: u32) -> bool {
    GAME.with(|slot| {
        let mut slot = slot.borrow_mut();
        *slot = BrowserGame::new(level).ok();
        slot.is_some()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn jb_key(key: u32) {
    game(|game| game.key(key));
}

#[unsafe(no_mangle)]
pub extern "C" fn jb_flags() -> u32 {
    game(|game| {
        u32::from(game.run.is_some())
            | (u32::from(game.practice.flying()) << 1)
            | (u32::from(game.practice.menu.is_some()) << 2)
            | (u32::from(game.help) << 3)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn jb_frame(seconds: f32, held: u32, look_x: f32, look_y: f32) -> *const u8 {
    game(|game| game.frame(seconds, held, Vec2::new(look_x, look_y)))
}

#[unsafe(no_mangle)]
pub extern "C" fn jb_audio_start(rate: u32) {
    if (8_000..=192_000).contains(&rate) {
        game(|game| {
            game.rate = rate;
            game.set_track(game.track);
        });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn jb_audio_render() -> *const f32 {
    game(|game| {
        let gain = GAINS[game.track] / 32768.0;
        for sample in &mut game.samples {
            *sample = f32::from(
                game.music
                    .as_mut()
                    .and_then(Iterator::next)
                    .unwrap_or_default(),
            ) * gain;
        }
        game.samples.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn jb_sounds() -> u32 {
    game(|game| std::mem::take(&mut game.sounds))
}

#[unsafe(no_mangle)]
pub extern "C" fn jb_volume() -> f32 {
    game(|game| {
        if game.muted {
            0.0
        } else {
            game.menu.volume as f32 / 32.0
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_drives_menu_flight_checkpoint_and_pcm_without_sdl() {
        let mut game = BrowserGame::new(0).unwrap();
        game.key(CONFIRM);
        game.key(CONFIRM);
        assert!(game.run.is_some());
        game.key(FLIGHT);
        game.frame(0.075, 1 << UP, Vec2::new(10.0, 50.0));
        assert!(game.practice.flying());
        game.key(CHEATS);
        game.key(DOWN);
        game.key(DOWN);
        game.key(CONFIRM);
        assert!(!game.practice.active());
        assert!(game.run.as_ref().unwrap().player.row > 0.0);
        game.rate = 48_000;
        game.set_track(0);
        assert!(
            game.music
                .as_mut()
                .unwrap()
                .take(96_000)
                .any(|sample| sample.unsigned_abs() > 100)
        );
    }
}
