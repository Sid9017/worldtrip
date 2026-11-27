//! What the game loads once after the window opens: the world's terrain, the
//! map and fog shaders and the sounds.
//!
//! Files are found under `assets/` in the app's folder: `GIZLET_APP_DIR` on
//! Gizlet OS, else next to the program, else the working directory (`cargo
//! run`). The sounds are placeholders made here from sine waves until real
//! ones arrive.

use crate::world::map::Map;
use raylib_sys::{self as ffi, Shader, Sound};
use std::cell::OnceCell;
use std::ffi::CString;
use std::path::PathBuf;
use std::rc::Rc;

pub struct Sounds {
    pub step: Sound,
    pub turn: Sound,
    pub unlock: Sound,
    pub reward: Sound,
    pub teleport: Sound,
    pub summon: Sound,
}

pub struct Assets {
    pub map: Rc<Map>,
    /// The survey map and the fog: None when they would not build, or
    /// with `WORLDTRIP_CPU_FOG=1`.
    pub map_shader: Option<Shader>,
    pub fog_shader: Option<Shader>,
    pub sounds: Option<Sounds>,
}

thread_local! {
    static ASSETS: OnceCell<Rc<Assets>> = const { OnceCell::new() };
}

pub fn get() -> Rc<Assets> {
    ASSETS.with(|a| a.get().cloned().expect("assets are loaded after the window opens"))
}

pub fn root() -> PathBuf {
    let mut tries = Vec::new();
    if let Some(d) = std::env::var_os("GIZLET_APP_DIR") {
        tries.push(PathBuf::from(d));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(bin) = exe.parent() {
            tries.push(bin.to_path_buf());
            if let Some(up) = bin.parent() {
                tries.push(up.to_path_buf());
            }
        }
    }
    tries.push(PathBuf::from("."));
    tries.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    tries.into_iter().find(|d| d.join("assets/world/terrain.bin").is_file()).unwrap_or_else(|| PathBuf::from("."))
}

fn shader(name: &str, source: String) -> Option<Shader> {
    if std::env::var("WORLDTRIP_CPU_FOG").is_ok_and(|v| v == "1") {
        return None;
    }
    let src = CString::new(source).ok()?;
    let s = unsafe { ffi::LoadShaderFromMemory(std::ptr::null(), src.as_ptr()) };
    // raylib falls back to its default shader when ours does not build.
    if s.id == 0 || s.id == unsafe { ffi::rlGetShaderIdDefault() } {
        eprintln!("worldtrip: the {name} shader did not build; drawing it on the CPU");
        return None;
    }
    Some(s)
}

/// A sound from a function of time in seconds returning -1..1.
fn synth(secs: f32, f: impl Fn(f32) -> f32) -> Sound {
    const RATE: u32 = 22050;
    let mut samples: Vec<i16> = (0..(secs * RATE as f32) as usize)
        .map(|i| (f(i as f32 / RATE as f32).clamp(-1.0, 1.0) * 0.6 * i16::MAX as f32) as i16)
        .collect();
    unsafe {
        let wave = ffi::Wave {
            frameCount: samples.len() as u32,
            sampleRate: RATE,
            sampleSize: 16,
            channels: 1,
            data: samples.as_mut_ptr().cast(),
        };
        ffi::LoadSoundFromWave(wave)
    }
}

fn tone(t: f32, hz: f32, decay: f32) -> f32 {
    (t * hz * std::f32::consts::TAU).sin() * (-t * decay).exp() * (t * 400.0).min(1.0)
}

fn sounds() -> Sounds {
    Sounds {
        step: synth(0.06, |t| tone(t, 180.0, 60.0) * 0.4),
        turn: synth(0.12, |t| tone(t, 330.0, 30.0) * 0.6 + tone(t, 660.0, 50.0) * 0.2),
        unlock: synth(0.9, |t| {
            [262.0, 330.0, 392.0, 523.0]
                .iter()
                .enumerate()
                .map(|(i, hz)| {
                    let at = t - i as f32 * 0.12;
                    if at > 0.0 {
                        tone(at, *hz, 5.0) * 0.35
                    } else {
                        0.0
                    }
                })
                .sum()
        }),
        reward: synth(0.5, |t| tone(t, 880.0, 7.0) * 0.4 + tone(t, 1320.0, 9.0) * 0.25),
        teleport: synth(0.8, |t| tone(t, 220.0 + t * 500.0, 3.0) * 0.5),
        summon: synth(0.7, |t| tone(t, 196.0, 4.0) * 0.4 + tone(t, 294.0, 4.0) * 0.3 + tone(t, 392.0, 5.0) * 0.2),
    }
}

/// Loads everything; call once after `InitWindow` (and `InitAudioDevice` for sounds).
pub fn load(audio: bool) -> Result<(), String> {
    let path = root().join("assets/world/terrain.bin");
    let map = Rc::new(Map::load(&path)?);
    let a = Assets {
        map,
        map_shader: shader("map", crate::ink::map_shader_source()),
        fog_shader: shader("fog", crate::ink::fog_shader_source()),
        sounds: audio.then(sounds),
    };
    ASSETS.with(|c| c.set(Rc::new(a)).map_err(|_| "assets loaded twice".to_string()))
}

/// Plays a sound when audio is available.
pub fn play(pick: impl FnOnce(&Sounds) -> Sound) {
    ASSETS.with(|a| {
        if let Some(s) = a.get().and_then(|a| a.sounds.as_ref()) {
            unsafe { ffi::PlaySound(pick(s)) };
        }
    });
}
