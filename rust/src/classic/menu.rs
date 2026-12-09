use super::frame::{Font, Frame, HEIGHT, PURPLE, Paint, Sprite, WIDTH};
use crate::{bitmap::Rgb, game::LEVELS};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Main,
    Levels,
    Settings,
    About,
}

pub enum Action {
    None,
    Start(usize),
    Configure,
    Quit,
}

pub struct Menu {
    page: Page,
    index: usize,
    unlocked: usize,
    pub auto_jump: bool,
    pub volume: i32,
    pub binding: Option<usize>,
}

impl Default for Menu {
    fn default() -> Self {
        Self {
            page: Page::Main,
            index: 0,
            unlocked: 0,
            auto_jump: true,
            volume: 32,
            binding: None,
        }
    }
}

impl Menu {
    pub fn unlock_all(&mut self) {
        self.unlocked = LEVELS - 1;
    }

    pub fn levels(&mut self, index: usize) {
        self.page = Page::Levels;
        self.index = index;
    }

    pub fn direct_level(&mut self, index: usize) {
        self.unlocked = self.unlocked.max(index);
        self.levels(index);
    }

    pub fn cleared(&mut self, level: usize) {
        self.unlocked = self.unlocked.max(level + 1).min(LEVELS - 1);
        self.levels(level + 1);
    }

    pub fn scroll(&mut self, down: bool) {
        if self.page != Page::About {
            self.index = (self.index + if down { 1 } else { 3 }) % 4;
        }
    }

    pub fn back(&mut self, left: bool) {
        if left && self.page == Page::Settings && self.index == 0 {
            self.volume = (self.volume - 2).max(0);
        } else if self.page != Page::Main {
            self.page = Page::Main;
            self.index = 0;
        }
    }

    pub fn confirm(&mut self) -> Action {
        match (self.page, self.index) {
            (Page::Main, 0) => self.levels(0),
            (Page::Main, 1) => {
                self.page = Page::Settings;
                self.index = 0;
            }
            (Page::Main, 2) => self.page = Page::About,
            (Page::Main, _) => return Action::Quit,
            (Page::Levels, index) if index < LEVELS && index <= self.unlocked => {
                return Action::Start(index);
            }
            (Page::Levels, index) if index < LEVELS => {}
            (Page::Settings, 0) => self.volume = (self.volume + 2).min(32),
            (Page::Settings, 1) => self.auto_jump = !self.auto_jump,
            (Page::Settings, 2) => return Action::Configure,
            _ => self.back(false),
        }
        Action::None
    }
}

pub struct MenuArt {
    backdrop: Sprite,
    stripe: Sprite,
    title: Sprite,
    panel: Sprite,
    button: Sprite,
    selected: Sprite,
    logo: Sprite,
    controls: Sprite,
    font: Font,
    edition: &'static str,
}

impl MenuArt {
    pub fn new(edition: &'static str) -> Self {
        Self {
            backdrop: Sprite::load(include_bytes!("../../../BITMAP/308.bmp")),
            stripe: Sprite::load(include_bytes!("../../../BITMAP/247.bmp")),
            title: Sprite::load(include_bytes!("../../../BITMAP/249.bmp")),
            panel: Sprite::load(include_bytes!("../../../BITMAP/248.bmp")),
            button: Sprite::load(include_bytes!("../../../BITMAP/250.bmp")),
            selected: Sprite::load(include_bytes!("../../../BITMAP/251.bmp")),
            logo: Sprite::load(include_bytes!("../../../BITMAP/253.bmp")),
            controls: Sprite::load(include_bytes!("../../../BITMAP/204.bmp")),
            font: Font::new(include_bytes!("../../../BITMAP/254.bmp"), false),
            edition,
        }
    }

    pub fn draw(&self, frame: &mut Frame, menu: &Menu) {
        let key = Paint::Key(PURPLE);
        if let Some(step) = menu.binding {
            frame.blit(&self.controls, [32, 15, 176, 42], [0, 0], key);
            frame.blit(
                &self.controls,
                [32, 140, 176, 25],
                [0, step as i32 * 25 + 47],
                key,
            );
            self.font
                .text(frame, [120, 287], "Esc to cancel", 1, [255; 3]);
            return;
        }

        frame.blit(&self.backdrop, [0, 0, WIDTH, HEIGHT], [0, 0], Paint::Copy);
        for y in (0..HEIGHT).step_by(10) {
            frame.blit(&self.stripe, [0, y, WIDTH, 10], [0, 0], Paint::Copy);
        }
        frame.blit(&self.title, [0, 0, WIDTH, 77], [0, 0], Paint::Copy);
        frame.blit(
            &self.panel,
            [0, HEIGHT - 48, WIDTH, 48],
            [0, 0],
            Paint::Copy,
        );
        frame.blit(
            &self.logo,
            [33, 286, 175, 23],
            [0, 0],
            Paint::Mask([255; 3]),
        );

        if menu.page == Page::About {
            for (y, line) in [
                (87, "JumpyBall"),
                (111, "Coder: Osaris"),
                (132, "Hekkus Sound System"),
                (154, "Graphics: Team PocketNew"),
                (177, "Testers: Kisswert, FMARC"),
                (207, self.edition),
                (246, "Enter or Esc to return"),
            ] {
                self.font.text(frame, [120, y], line, 1, [0; 3]);
            }
            return;
        }

        let (items, tips) = match menu.page {
            Page::Main => (
                ["Play", "Settings", "About", "Exit"],
                [
                    ["Choose a track", "and play"],
                    ["Set the sound volume", "and other settings"],
                    ["About the team", "who made this game"],
                    ["Exit JumpyBall", "See you next time!"],
                ],
            ),
            Page::Levels => (
                ["Level 1", "Level 2", "Level 3", "Back"],
                [
                    ["Are you ready?", "Good luck!"],
                    ["Are you ready?", "Good luck!"],
                    ["Are you ready?", "Good luck!"],
                    ["Return to the", "main menu"],
                ],
            ),
            Page::Settings => (
                [
                    "Sound",
                    if menu.auto_jump {
                        "Auto-Jump [X]"
                    } else {
                        "Auto-Jump [ ]"
                    },
                    "Controls",
                    "Back",
                ],
                [
                    ["Volume of sound", "effects and music"],
                    ["Jump when you are", "close to the border"],
                    ["Set the", "controls"],
                    ["Return to the", "main menu"],
                ],
            ),
            Page::About => unreachable!(),
        };
        for (index, name) in items.into_iter().enumerate() {
            let selected = menu.index == index;
            let y = 75 + index as i32 * 41;
            if selected {
                frame.blit(&self.selected, [0, y, 200, 32], [10, 0], key);
            } else {
                frame.blit(&self.button, [0, y, 160, 32], [0, 0], key);
            }
            let locked = menu.page == Page::Levels && index < LEVELS && index > menu.unlocked;
            let tint = if locked { [127, 125, 125] } else { [255; 3] };
            self.font.text(
                frame,
                [35 + i32::from(selected) * 16, y + 12],
                name,
                0,
                tint,
            );
        }
        if menu.page == Page::Settings {
            let x = 90 + i32::from(menu.index == 0) * 16;
            frame.blit(
                &self.stripe,
                [x, 91, menu.volume * 2, 5],
                [(32 - menu.volume) * 2, 0],
                key,
            );
        }
        let tip = if menu.page == Page::Levels && menu.index < LEVELS && menu.index > menu.unlocked
        {
            ["Finish the previous", "level to unlock"]
        } else {
            tips[menu.index]
        };
        for (line, y) in tip.into_iter().zip([241, 256]) {
            self.font.text(frame, [120, y], line, 1, [0; 3]);
        }
    }

    pub fn label(&self, frame: &mut Frame, position: [i32; 2], text: &str, align: i32, tint: Rgb) {
        self.font.text(frame, position, text, align, tint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_unlocks_the_next_level_after_completion() {
        let mut menu = Menu::default();
        menu.confirm();
        assert!(matches!(menu.confirm(), Action::Start(0)));
        menu.scroll(true);
        assert!(matches!(menu.confirm(), Action::None));
        menu.cleared(0);
        assert!(matches!(menu.confirm(), Action::Start(1)));
    }
}
