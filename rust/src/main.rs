#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use jumpyball_rust::{
    audio::{Audio, Effect},
    bitmap::save_rgb,
    classic::{Action, Classic, HEIGHT, Menu, WIDTH},
    game::{Controls, LEVELS, Run, STEPS_PER_SECOND},
    keys::{self, DEFAULT_KEYS},
};
#[cfg(target_os = "windows")]
use sdl2::messagebox::{MessageBoxFlag, show_simple_message_box};
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::Scancode,
    pixels::PixelFormatEnum,
};

const TITLE: &str = "JumpyBall Classic - Rust";

#[derive(Default)]
struct Options {
    level: Option<usize>,
    frames: Option<u32>,
    screenshot: Option<PathBuf>,
    mute: bool,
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
            let parse_level = |value: &str| {
                value
                    .parse::<usize>()
                    .ok()
                    .filter(|level| (1..=LEVELS).contains(level))
                    .map(|level| level - 1)
                    .ok_or_else(|| format!("--level expects 1 through {LEVELS}"))
            };
            match text.as_ref() {
                "--level" => {
                    options.level = Some(parse_level(&value(&mut args)?.to_string_lossy())?)
                }
                "--frames" => {
                    options.frames = Some(
                        value(&mut args)?
                            .to_string_lossy()
                            .parse()
                            .map_err(|_| "Invalid --frames")?,
                    )
                }
                "--screenshot" => options.screenshot = Some(value(&mut args)?.into()),
                "--mute" => options.mute = true,
                _ if text.starts_with("--level=") => options.level = Some(parse_level(&text[8..])?),
                _ => return Err(format!("Unknown argument {text}")),
            }
        }
        Ok(options)
    }
}

fn screenshot(options: &Options, path: &Path) -> Result<(), String> {
    let mut classic = Classic::new();
    let menu = Menu::default();
    let run = options.level.map(|index| {
        let mut run = Run::new(index, true);
        for _ in 0..options.frames.unwrap_or(420) {
            run.step(Controls {
                up: true,
                ..Controls::default()
            });
        }
        run
    });
    classic.draw(&menu, run.as_ref());
    save_rgb(path, WIDTH as usize, HEIGHT as usize, &classic.frame.rgb())
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn run(options: Options) -> Result<(), String> {
    if let Some(path) = &options.screenshot {
        return screenshot(&options, path);
    }
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    sdl2::hint::set("SDL_RENDER_SCALE_QUALITY", "nearest");
    let window = video
        .window(TITLE, WIDTH as u32 * 2, HEIGHT as u32 * 2)
        .position_centered()
        .resizable()
        .build()
        .map_err(|error| error.to_string())?;
    let mut canvas = window
        .into_canvas()
        .build()
        .map_err(|error| error.to_string())?;
    canvas
        .set_logical_size(WIDTH as u32, HEIGHT as u32)
        .map_err(|error| error.to_string())?;
    let creator = canvas.texture_creator();
    let mut texture = creator
        .create_texture_streaming(PixelFormatEnum::RGB565, WIDTH as u32, HEIGHT as u32)
        .map_err(|error| error.to_string())?;
    let mut events = sdl.event_pump()?;
    let binding_path = sdl2::filesystem::pref_path("JumpyBall", "Classic Rust")
        .ok()
        .map(|dir| PathBuf::from(dir).join("keys.cfg"));
    let mut keys = binding_path
        .as_deref()
        .and_then(keys::load)
        .unwrap_or(DEFAULT_KEYS);
    let mut draft = keys;
    let mut classic = Classic::new();
    let mut menu = Menu::default();
    let mut stage = options.level.map(|level| Run::new(level, menu.auto_jump));
    if let Some(level) = options.level {
        menu.direct_level(level);
    }
    let mut audio = if options.mute {
        None
    } else {
        Audio::open(&sdl)
            .map_err(|error| eprintln!("Audio unavailable: {error}"))
            .ok()
    };
    if stage.is_some()
        && let Some(audio) = &mut audio
    {
        audio.game_music();
    }
    let step = Duration::from_secs(1) / STEPS_PER_SECOND;
    let frame_time = Duration::from_secs_f64(1.0 / 60.0);
    let mut last_frame = Instant::now();
    let mut debt = Duration::ZERO;
    let mut jumped = false;
    let mut focused = true;
    let mut frames = 0;
    'game: loop {
        let now = Instant::now();
        debt += (now - last_frame).min(Duration::from_millis(100));
        last_frame = now;
        for event in events.poll_iter() {
            match event {
                Event::Quit { .. } => break 'game,
                Event::Window {
                    win_event: WindowEvent::FocusLost,
                    ..
                } => {
                    focused = false;
                    jumped = false;
                }
                Event::Window {
                    win_event: WindowEvent::FocusGained,
                    ..
                } => focused = true,
                Event::KeyDown {
                    scancode: Some(key),
                    repeat: false,
                    ..
                } => {
                    if let Some(index) = menu.binding {
                        if key == Scancode::Escape {
                            menu.binding = None;
                        } else if !draft[..index].contains(&key)
                            && (index == 5 || key != Scancode::Return)
                        {
                            draft[index] = key;
                            if index + 1 == draft.len() {
                                keys = draft;
                                if let Some(path) = &binding_path {
                                    keys::save(path, keys);
                                }
                                menu.binding = None;
                            } else {
                                menu.binding = Some(index + 1);
                            }
                        }
                    } else if stage.is_some() {
                        if key == keys[5] || key == Scancode::Escape || key == Scancode::Return {
                            stage = None;
                            jumped = false;
                            if let Some(audio) = &mut audio {
                                audio.menu_music();
                            }
                        } else if key == keys[4] {
                            jumped = true;
                        }
                    } else {
                        let action = if [keys[1], keys[4], keys[5], Scancode::Return].contains(&key)
                        {
                            menu.confirm()
                        } else if key == keys[2] || key == keys[3] {
                            menu.scroll(key == keys[3]);
                            Action::None
                        } else if key == keys[0] || key == Scancode::Escape {
                            menu.back(key == keys[0]);
                            Action::None
                        } else {
                            continue;
                        };
                        if let Some(audio) = &mut audio {
                            audio.set_volume(menu.volume as f32 / 32.0);
                            audio.play(Effect::Menu);
                        }
                        match action {
                            Action::Start(level) => {
                                stage = Some(Run::new(level, menu.auto_jump));
                                debt = Duration::ZERO;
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
        let keyboard = events.keyboard_state();
        let held = |index: usize| focused && keyboard.is_scancode_pressed(keys[index]);
        while debt >= step {
            debt -= step;
            if focused && let Some(run) = &mut stage {
                let result = run.step(Controls {
                    left: held(0),
                    right: held(1),
                    up: held(2),
                    down: held(3),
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
        classic.draw(&menu, stage.as_ref());
        texture.with_lock(None, |dest, pitch| {
            for (row, source) in dest
                .chunks_mut(pitch)
                .zip(classic.frame.pixels.chunks_exact(WIDTH as usize))
            {
                for (pixel, &source) in row.chunks_exact_mut(2).zip(source) {
                    pixel.copy_from_slice(&source.to_ne_bytes());
                }
            }
        })?;
        canvas.clear();
        canvas.copy(&texture, None, None)?;
        canvas.present();
        frames += 1;
        if options.frames.is_some_and(|limit| frames >= limit) {
            break;
        }
        std::thread::sleep(frame_time.saturating_sub(now.elapsed()));
    }
    Ok(())
}

fn main() {
    let result = Options::parse().and_then(run);
    if let Err(error) = result {
        eprintln!("{TITLE}: {error}");
        #[cfg(target_os = "windows")]
        if !std::env::args_os().any(|arg| arg == "--frames" || arg == "--screenshot") {
            let _ = show_simple_message_box(MessageBoxFlag::ERROR, TITLE, &error, None);
        }
        std::process::exit(1);
    }
}
