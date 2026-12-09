use std::path::Path;

use sdl2::keyboard::Scancode;

pub const DEFAULT_KEYS: [Scancode; 6] = [
    Scancode::Left,
    Scancode::Right,
    Scancode::Up,
    Scancode::Down,
    Scancode::Space,
    Scancode::Return,
];

pub fn load(path: &Path) -> Option<[Scancode; 6]> {
    let text = std::fs::read_to_string(path).ok()?;
    let keys = text
        .split_whitespace()
        .map(|code| Scancode::from_i32(code.parse().ok()?))
        .collect::<Option<Vec<_>>>()?;
    let keys: [Scancode; 6] = keys.try_into().ok()?;
    keys.iter()
        .enumerate()
        .all(|(index, key)| !keys[..index].contains(key))
        .then_some(keys)
}

pub fn save(path: &Path, keys: [Scancode; 6]) {
    let text: String = keys
        .into_iter()
        .map(|key| format!("{}\n", key as i32))
        .collect();
    if let Err(error) = std::fs::write(path, text) {
        eprintln!("Unable to save controls: {error}");
    }
}
