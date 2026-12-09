#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod display;
mod practice;
mod render;
mod software;
mod textures;
mod ui;
mod world;

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use display::Display;
use glam::{Vec2, Vec3};
use jumpyball_rust::{
    audio::{Audio, Effect},
    bitmap::save_rgb,
    classic::{Action, Menu},
    game::{Controls, LEVELS, Run, STEPS_PER_SECOND},
    keys::{self, DEFAULT_KEYS},
};
use practice::Practice;
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::Scancode,
};
use ui::Ui;

const TITLE: &str = "JumpyBall 3D";

#[derive(Default)]
struct Options {
    level: Option<usize>,
    screenshot: Option<PathBuf>,
    graphics_info: Option<PathBuf>,
    frames: Option<u32>,
    mute: bool,
    software: bool,
}

impl Options {
    fn parse() -> Result<Self, String> {
        let mut options = Self::default();
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            let text = arg.to_string_lossy();
            let value = |args: &mut std::iter::Skip<std::env::ArgsOs>| {
                args.next()
                    .ok_or_else(|| format!("Missing value for {text}"))
            };
            match text.as_ref() {
                "--level" => {
                    let level = value(&mut args)?
                        .to_string_lossy()
                        .parse::<usize>()
                        .ok()
                        .filter(|level| (1..=LEVELS).contains(level))
                        .ok_or_else(|| format!("--level expects 1 through {LEVELS}"))?;
                    options.level = Some(level - 1);
                }
                "--screenshot" => options.screenshot = Some(value(&mut args)?.into()),
                "--graphics-info" => options.graphics_info = Some(value(&mut args)?.into()),
                "--frames" => {
                    options.frames = Some(
                        value(&mut args)?
                            .to_string_lossy()
                            .parse()
                            .map_err(|_| "Invalid --frames")?,
                    )
                }
                "--mute" => options.mute = true,
                "--software" | "--allow-software" => options.software = true,
                _ => return Err(format!("Unknown argument {text}")),
            }
        }
        Ok(options)
    }
}

fn run(options: Options) -> Result<(), String> {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let mut display = Display::new(&video, options.screenshot.is_some(), options.software)?;
    if let Some(path) = &options.graphics_info {
        std::fs::write(path, &display.info)
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }
    let mut menu = Menu::default();
    menu.unlock_all();
    let mut stage = options.level.map(|index| Run::new(index, menu.auto_jump));
    if let Some(run) = &stage {
        menu.direct_level(run.level.index);
        display.set_course(&run.level);
    }
    let mut hud = Ui::new();
    let mut practice = Practice::default();

    if let Some(path) = options.screenshot {
        if let Some(run) = &mut stage {
            for _ in 0..options.frames.unwrap_or(420) {
                run.step(Controls {
                    up: true,
                    ..Controls::default()
                });
            }
        }
        display.draw(
            stage.as_ref(),
            None,
            hud.draw(&menu, stage.as_ref(), false, &practice),
        )?;
        let (size, pixels) = display.screenshot()?;
        return save_rgb(&path, size.0 as usize, size.1 as usize, &pixels)
            .map_err(|error| format!("{}: {error}", path.display()));
    }

    let mut audio = Audio::open(&sdl)
        .map_err(|error| eprintln!("Audio unavailable: {error}"))
        .ok();
    let mut muted = options.mute;
    if let Some(audio) = &mut audio {
        audio.set_volume(if muted { 0.0 } else { 1.0 });
        if stage.is_some() {
            audio.game_music();
        }
    }
    let binding_path = sdl2::filesystem::pref_path("JumpyBall", "3D")
        .ok()
        .map(|folder| PathBuf::from(folder).join("keys.cfg"));
    let mut bindings = binding_path
        .as_deref()
        .and_then(keys::load)
        .filter(|keys| !keys.contains(&Scancode::F2))
        .unwrap_or(DEFAULT_KEYS);
    let mut draft = bindings;
    let mut jumped = false;
    let mut focused = display.window.has_input_focus();
    let mut paused = false;
    let mouse = sdl.mouse();
    let mut captured = false;
    let mut held_over = Vec::new();
    let mut events = sdl.event_pump()?;
    let mut previous = Instant::now();
    let step = Duration::from_secs(1) / STEPS_PER_SECOND;
    let mut debt = Duration::ZERO;
    let mut frames = 0;
    'game: loop {
        let now = Instant::now();
        let elapsed = (now - previous).min(Duration::from_millis(100));
        debt += elapsed;
        previous = now;
        let mut mouse_delta = Vec2::ZERO;
        let mut suppress_held = false;
        for event in events.poll_iter() {
            match event {
                Event::Quit { .. } => break 'game,
                Event::Window {
                    win_event: WindowEvent::FocusLost,
                    ..
                } => {
                    focused = false;
                    jumped = false;
                    debt = Duration::ZERO;
                    mouse_delta = Vec2::ZERO;
                }
                Event::Window {
                    win_event: WindowEvent::FocusGained,
                    ..
                } => focused = true,
                Event::MouseMotion { xrel, yrel, .. }
                    if captured && focused && practice.flying() =>
                {
                    mouse_delta += Vec2::new(xrel as f32, yrel as f32);
                }
                Event::KeyUp {
                    scancode: Some(key),
                    ..
                } => held_over.retain(|&held| held != key),
                Event::KeyDown {
                    scancode: Some(key),
                    keymod,
                    repeat: false,
                    ..
                } if focused => {
                    if let Some(index) = menu.binding {
                        if key == Scancode::Escape {
                            menu.binding = None;
                        } else if !draft[..index].contains(&key)
                            && ![
                                Scancode::F2,
                                Scancode::F11,
                                Scancode::P,
                                Scancode::R,
                                Scancode::M,
                                Scancode::Tab,
                            ]
                            .contains(&key)
                            && (key != Scancode::Return || index == 5)
                        {
                            draft[index] = key;
                            if index + 1 == draft.len() {
                                bindings = draft;
                                if let Some(path) = &binding_path {
                                    keys::save(path, bindings);
                                }
                                menu.binding = None;
                            } else {
                                menu.binding = Some(index + 1);
                            }
                        }
                        continue;
                    }
                    if key == Scancode::F11 {
                        display.toggle_fullscreen()?;
                    } else if key == Scancode::M {
                        muted = !muted;
                        if let Some(audio) = &mut audio {
                            audio.set_volume(if muted {
                                0.0
                            } else {
                                menu.volume as f32 / 32.0
                            });
                        }
                    } else if let Some(run) = &mut stage {
                        if practice.handle_key(key, keymod, run) {
                            jumped = false;
                            debt = Duration::ZERO;
                            mouse_delta = Vec2::ZERO;
                            suppress_held |= !practice.active();
                        } else if [Scancode::Escape, Scancode::Return, bindings[5]].contains(&key) {
                            stage = None;
                            jumped = false;
                            if let Some(audio) = &mut audio {
                                audio.menu_music();
                            }
                        } else if key == bindings[4] && !paused {
                            jumped = true;
                        } else if key == Scancode::P {
                            paused = !paused;
                            jumped = false;
                            debt = Duration::ZERO;
                        } else if key == Scancode::R {
                            stage = Some(Run::new(run.level.index, menu.auto_jump));
                            paused = false;
                            jumped = false;
                            debt = Duration::ZERO;
                        }
                    } else {
                        let action = if [bindings[1], bindings[4], bindings[5], Scancode::Return]
                            .contains(&key)
                        {
                            menu.confirm()
                        } else if key == bindings[2] || key == bindings[3] {
                            menu.scroll(key == bindings[3]);
                            Action::None
                        } else if key == bindings[0] || key == Scancode::Escape {
                            menu.back(key == bindings[0]);
                            Action::None
                        } else if key == Scancode::Tab {
                            menu.auto_jump = !menu.auto_jump;
                            Action::None
                        } else if let Some(index) = [Scancode::Num1, Scancode::Num2, Scancode::Num3]
                            .iter()
                            .position(|&choice| choice == key)
                        {
                            menu.direct_level(index);
                            Action::None
                        } else {
                            continue;
                        };
                        if let Some(audio) = &mut audio {
                            audio.set_volume(if muted {
                                0.0
                            } else {
                                menu.volume as f32 / 32.0
                            });
                            audio.play(Effect::Menu);
                        }
                        match action {
                            Action::Start(level) => {
                                let run = Run::new(level, menu.auto_jump);
                                display.set_course(&run.level);
                                stage = Some(run);
                                debt = Duration::ZERO;
                                jumped = false;
                                paused = false;
                                if let Some(audio) = &mut audio {
                                    audio.game_music();
                                }
                            }
                            Action::Configure => menu.binding = Some(0),
                            Action::Quit => break 'game,
                            Action::None => {}
                        }
                    }
                }
                _ => {}
            }
        }

        let flying = focused && practice.flying();
        if flying != captured {
            mouse.set_relative_mouse_mode(flying);
            captured = mouse.relative_mouse_mode();
            mouse_delta = Vec2::ZERO;
        }
        let keyboard = events.keyboard_state();
        if suppress_held {
            held_over.clear();
            held_over.extend(keyboard.pressed_scancodes());
        }
        let pressed = |key| keyboard.is_scancode_pressed(key);
        if flying && let Some(camera) = &mut practice.flight {
            let axis = |positive, negative| (i32::from(positive) - i32::from(negative)) as f32;
            camera.update(
                mouse_delta,
                Vec3::new(
                    axis(pressed(Scancode::D), pressed(Scancode::A)),
                    axis(
                        pressed(Scancode::Space),
                        pressed(Scancode::LCtrl) || pressed(Scancode::RCtrl),
                    ),
                    axis(pressed(Scancode::W), pressed(Scancode::S)),
                ),
                pressed(Scancode::LShift) || pressed(Scancode::RShift),
                elapsed.as_secs_f32(),
            );
        }
        if !focused || paused || practice.active() {
            debt = Duration::ZERO;
        }
        let available = |key| pressed(key) && !held_over.contains(&key);
        let held = |index: usize, alternate: Scancode| {
            available(bindings[index]) || (!bindings.contains(&alternate) && available(alternate))
        };
        while debt >= step {
            debt -= step;
            if let Some(run) = &mut stage {
                let result = run.step(Controls {
                    left: held(0, Scancode::A),
                    right: held(1, Scancode::D),
                    up: held(2, Scancode::W),
                    down: held(3, Scancode::S),
                    jump: std::mem::take(&mut jumped),
                });
                if result.landed
                    && let Some(audio) = &mut audio
                {
                    audio.play(Effect::Bounce);
                }
                if result.finished {
                    menu.cleared(run.level.index);
                    stage = None;
                    if let Some(audio) = &mut audio {
                        audio.menu_music();
                    }
                }
            }
        }
        let size = display.size();
        if size.0 < 3 || size.1 < 4 {
            std::thread::sleep(Duration::from_millis(25));
            continue;
        }
        display.draw(
            stage.as_ref(),
            practice.flight.as_ref(),
            hud.draw(&menu, stage.as_ref(), paused, &practice),
        )?;
        display.present(&events)?;
        frames += 1;
        if options.frames.is_some_and(|limit| frames >= limit) {
            break;
        }
        if !display.vsync {
            std::thread::sleep(Duration::from_secs_f64(1.0 / 60.0).saturating_sub(now.elapsed()));
        }
    }
    if captured {
        mouse.set_relative_mouse_mode(false);
    }
    Ok(())
}

fn main() {
    if let Err(error) = Options::parse().and_then(run) {
        eprintln!("{TITLE}: {error}");
        #[cfg(target_os = "windows")]
        if !std::env::args_os().any(|arg| arg == "--screenshot" || arg == "--frames") {
            use sdl2::messagebox::{MessageBoxFlag, show_simple_message_box};
            let _ = show_simple_message_box(MessageBoxFlag::ERROR, TITLE, &error, None);
        }
        std::process::exit(1);
    }
}
