use std::sync::OnceLock;

use sdl2::{
    Sdl,
    audio::{AudioCVT, AudioCallback, AudioDevice, AudioFormat, AudioSpecDesired, AudioSpecWAV},
    rwops::RWops,
};
use xmrs::core::module::Module;
use xmrsplayer::prelude::XmrsPlayer;

const MUSIC: [&[u8]; 3] = [
    include_bytes!("../../Musics/mainmenu.tkm"),
    include_bytes!("../../Musics/music1.tkm"),
    include_bytes!("../../Musics/music2.tkm"),
];
const EFFECTS: [&[u8]; 2] = [
    include_bytes!("../../Sounds/sblam.wav"),
    include_bytes!("../../Sounds/smenu.wav"),
];
const GAINS: [f32; 3] = [0.3125, 0.625, 0.875];
static MODULES: OnceLock<Result<[Module; 3], String>> = OnceLock::new();

#[derive(Clone, Copy)]
pub enum Effect {
    Bounce,
    Menu,
}

pub struct Audio {
    device: AudioDevice<Mixer>,
    next_track: usize,
}

impl Audio {
    pub fn open(sdl: &Sdl) -> Result<Self, String> {
        let modules = MODULES
            .get_or_init(|| {
                let load = |index: usize| {
                    Module::load_mod(MUSIC[index])
                        .map_err(|err| format!("Music {}: {err:?}", index + 1))
                };
                Ok([load(0)?, load(1)?, load(2)?])
            })
            .as_ref()
            .map_err(Clone::clone)?;
        let audio = sdl.audio()?;
        let mut device = audio.open_playback(
            None,
            &AudioSpecDesired {
                freq: Some(48_000),
                channels: Some(2),
                samples: Some(1024),
            },
            |spec| Mixer {
                modules,
                rate: spec.freq as u32,
                music: XmrsPlayer::new(&modules[0], spec.freq as u32, 0),
                track: 0,
                effects: [Vec::new(), Vec::new()],
                voices: [None; 2],
                master: 1.0,
            },
        )?;
        let rate = device.spec().freq;
        device.lock().effects = [
            load_effect(EFFECTS[0], rate)?,
            load_effect(EFFECTS[1], rate)?,
        ];
        device.resume();
        Ok(Self {
            device,
            next_track: 1,
        })
    }

    pub fn menu_music(&mut self) {
        self.set_track(0);
    }

    pub fn game_music(&mut self) {
        self.set_track(self.next_track);
        self.next_track = 3 - self.next_track;
    }

    pub fn play(&mut self, effect: Effect) {
        self.device.lock().voices[effect as usize] = Some(0);
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.device.lock().master = volume.clamp(0.0, 1.0);
    }

    fn set_track(&mut self, track: usize) {
        let mut mixer = self.device.lock();
        mixer.music = XmrsPlayer::new(&mixer.modules[track], mixer.rate, 0);
        mixer.track = track;
    }
}

fn load_effect(bytes: &[u8], rate: i32) -> Result<Vec<[i16; 2]>, String> {
    let wave = AudioSpecWAV::load_wav_rw(&mut RWops::from_bytes(bytes)?)?;
    let converter = AudioCVT::new(
        wave.format,
        wave.channels,
        wave.freq,
        AudioFormat::s16_sys(),
        2,
        rate,
    )?;
    Ok(converter
        .convert(wave.buffer().to_vec())
        .chunks_exact(4)
        .map(|frame| {
            [
                i16::from_ne_bytes([frame[0], frame[1]]),
                i16::from_ne_bytes([frame[2], frame[3]]),
            ]
        })
        .collect())
}

struct Mixer {
    modules: &'static [Module; 3],
    rate: u32,
    music: XmrsPlayer<'static>,
    track: usize,
    effects: [Vec<[i16; 2]>; 2],
    voices: [Option<usize>; 2],
    master: f32,
}

impl AudioCallback for Mixer {
    type Channel = f32;

    fn callback(&mut self, out: &mut [f32]) {
        let music_gain = GAINS[self.track] / 32768.0;
        for out in out.chunks_exact_mut(2) {
            if let Some(left) = self.music.next() {
                out[0] = f32::from(left) * music_gain;
                out[1] = f32::from(self.music.next().unwrap_or_default()) * music_gain;
            } else {
                out.fill(0.0);
            }
            for (index, voice) in self.voices.iter_mut().enumerate() {
                let Some(cursor) = *voice else { continue };
                if let Some(sample) = self.effects[index].get(cursor) {
                    let gain = [0.5, 1.0][index] / 32768.0;
                    out[0] += f32::from(sample[0]) * gain;
                    out[1] += f32::from(sample[1]) * gain;
                    *voice = Some(cursor + 1);
                } else {
                    *voice = None;
                }
            }
            for sample in out {
                *sample = (*sample * self.master).clamp(-1.0, 1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_music_loads_and_produces_audible_pcm() {
        for bytes in MUSIC {
            let module = Module::load_mod(bytes).unwrap();
            let peak = XmrsPlayer::new(&module, 48_000, 0)
                .take(96_000)
                .map(i16::unsigned_abs)
                .max()
                .unwrap();
            assert!(peak > 100);
        }
    }
}
