use jumpyball_rust::game::Run;
#[cfg(feature = "desktop")]
use sdl2::keyboard::{Mod, Scancode};

use crate::world::FlightCamera;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cheat {
    FreeCamera,
    AirJumps,
    NextCheckpoint,
    Close,
}

impl Cheat {
    pub const ITEMS: [Self; 4] = [
        Self::FreeCamera,
        Self::AirJumps,
        Self::NextCheckpoint,
        Self::Close,
    ];

    fn scroll(self, down: bool) -> Self {
        let length = Self::ITEMS.len();
        let offset = if down { 1 } else { length - 1 };
        Self::ITEMS[(self as usize + offset) % length]
    }
}

#[derive(Default)]
pub struct Practice {
    pub menu: Option<Cheat>,
    pub flight: Option<FlightCamera>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Cheats,
    Flight,
    Up,
    Down,
    Back,
    Confirm,
    Other,
}

impl Practice {
    pub fn active(&self) -> bool {
        self.menu.is_some() || self.flight.is_some()
    }

    pub fn flying(&self) -> bool {
        self.flight.is_some() && self.menu.is_none()
    }

    #[cfg(feature = "desktop")]
    pub fn handle_key(&mut self, key: Scancode, modifiers: Mod, run: &mut Run) -> bool {
        let command = if key == Scancode::C
            && modifiers.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD)
            && modifiers.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD)
        {
            Command::Cheats
        } else {
            match key {
                Scancode::F2 => Command::Flight,
                Scancode::Up | Scancode::W => Command::Up,
                Scancode::Down | Scancode::S => Command::Down,
                Scancode::Escape => Command::Back,
                Scancode::Return | Scancode::Space => Command::Confirm,
                _ => Command::Other,
            }
        };
        self.command(command, run)
    }

    pub fn command(&mut self, command: Command, run: &mut Run) -> bool {
        if command == Command::Cheats {
            self.menu = self.menu.is_none().then_some(Cheat::FreeCamera);
        } else if command == Command::Flight {
            self.toggle_camera(run);
        } else if let Some(selected) = self.menu {
            match command {
                Command::Up => self.menu = Some(selected.scroll(false)),
                Command::Down => self.menu = Some(selected.scroll(true)),
                Command::Back => self.menu = None,
                Command::Confirm => match selected {
                    Cheat::FreeCamera => self.toggle_camera(run),
                    Cheat::AirJumps => run.air_jumps = !run.air_jumps,
                    Cheat::NextCheckpoint => {
                        if run.warp_to_next_checkpoint() {
                            *self = Self::default();
                        }
                    }
                    Cheat::Close => self.menu = None,
                },
                _ => {}
            }
        } else if self.flight.is_some() {
            if command == Command::Back {
                self.flight = None;
            }
        } else {
            return false;
        }
        true
    }

    fn toggle_camera(&mut self, run: &Run) {
        self.flight = self
            .flight
            .is_none()
            .then(|| FlightCamera::new(&run.player));
        self.menu = None;
    }
}

#[cfg(all(test, feature = "desktop"))]
mod tests {
    use super::*;

    #[test]
    fn menu_takes_priority_and_escape_closes_one_mode_at_a_time() {
        let mut practice = Practice::default();
        let mut run = Run::new(0, true);
        assert!(!practice.handle_key(Scancode::C, Mod::LCTRLMOD, &mut run));
        assert!(practice.handle_key(Scancode::F2, Mod::NOMOD, &mut run));
        assert!(practice.flying());
        assert!(practice.handle_key(Scancode::C, Mod::RCTRLMOD | Mod::LSHIFTMOD, &mut run));
        assert!(practice.active());
        assert!(!practice.flying());
        assert_eq!(practice.menu, Some(Cheat::FreeCamera));
        assert!(practice.handle_key(Scancode::R, Mod::NOMOD, &mut run));
        assert!(practice.handle_key(Scancode::Escape, Mod::NOMOD, &mut run));
        assert!(practice.flying());
        assert!(practice.handle_key(Scancode::Escape, Mod::NOMOD, &mut run));
        assert!(!practice.active());
        assert!(!practice.handle_key(Scancode::Return, Mod::NOMOD, &mut run));
    }

    #[test]
    fn menu_can_toggle_air_jumps_and_warp_from_flight() {
        let mut practice = Practice::default();
        let mut run = Run::new(0, true);
        let checkpoint = run.next_checkpoint().unwrap();
        practice.handle_key(Scancode::F2, Mod::NOMOD, &mut run);
        practice.handle_key(Scancode::C, Mod::LCTRLMOD | Mod::RSHIFTMOD, &mut run);
        practice.handle_key(Scancode::S, Mod::NOMOD, &mut run);
        practice.handle_key(Scancode::Return, Mod::NOMOD, &mut run);
        assert!(run.air_jumps);
        assert_eq!(practice.menu, Some(Cheat::AirJumps));
        practice.handle_key(Scancode::Down, Mod::NOMOD, &mut run);
        practice.handle_key(Scancode::Space, Mod::NOMOD, &mut run);
        assert!(!practice.active());
        assert!(run.air_jumps);
        assert!(run.player.row > 0.0);
        assert_ne!(run.next_checkpoint(), Some(checkpoint));
    }
}
