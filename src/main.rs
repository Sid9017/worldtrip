//! Worldtrip · 墨游天下: a world-travel puzzle exploration game for Gizlet
//! OS. Walk the real world's land from a random spawn, lift the fog as you
//! go, open old locks for materials and travel between waystones.
//!
//! Environment:
//! - `GIZLET_SAVE_DIR`: where progress is kept (`./save` otherwise).
//! - `GIZLET_LANG`: `en` for English; Simplified Chinese otherwise.
//! - `GIZLET_SWAP_AB=1`: swap the A and B buttons.
//! - `WORLDTRIP_WINDOW=WxH`: the desktop window size (default 1280x960).
//! - `WORLDTRIP_AUTOPILOT=1`: the traveller walks to sites and solves puzzles by itself.
//! - `WORLDTRIP_MUTE=1`: no sound.
//! - `WORLDTRIP_CPU_FOG=1`: draw the fog without its shader.
//! - `WORLDTRIP_CAPTURE=FILE.png` with `WORLDTRIP_SCENE` (`title`, `world`,
//!   `reveal`, `atlas`, `puzzle`, `workshop`, `codex`, `icon`), `WORLDTRIP_SEED` (the
//!   journey) and `WORLDTRIP_AT` (seconds into the scene): render one frame
//!   to a PNG and exit. Captures never touch the save.

mod app;
mod art;
mod assets;
mod data;
#[cfg(all(target_os = "linux", feature = "gizlet-os"))]
mod evdev;
mod fx;
mod gfx;
mod ink;
mod input;
mod puzzle;
mod save;
mod screens;
mod text;
mod world;

use app::{App, Screen};
use raylib_sys::{self as ffi, ConfigFlags as F};
use std::ffi::CString;

/// Without a window system: raylib's DRM platform on the whole panel.
const KMS: bool = cfg!(feature = "gizlet-os");

fn env_size(name: &str) -> Option<(i32, i32)> {
    let v = std::env::var(name).ok()?;
    let (w, h) = v.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn env_num<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok()?.parse().ok()
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("worldtrip {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let capture = std::env::var("WORLDTRIP_CAPTURE").ok();
    let (w, h) = if KMS { (0, 0) } else { env_size("WORLDTRIP_WINDOW").unwrap_or((1280, 960)) };
    let mut flags = F::FLAG_VSYNC_HINT as u32;
    if !KMS {
        flags |= F::FLAG_MSAA_4X_HINT as u32 | F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32;
    }
    if capture.is_some() {
        flags |= F::FLAG_WINDOW_HIDDEN as u32;
    }
    unsafe {
        ffi::SetTraceLogLevel(if KMS { ffi::TraceLogLevel::LOG_INFO } else { ffi::TraceLogLevel::LOG_ERROR } as i32);
        ffi::SetConfigFlags(flags);
        ffi::InitWindow(w, h, c"Worldtrip · 墨游天下".as_ptr());
        if !ffi::IsWindowReady() {
            eprintln!("worldtrip: the display could not be opened");
            std::process::exit(1);
        }
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(60);
        if !KMS {
            ffi::SetWindowMinSize(320, 240);
        }
    }
    // Sound is a bonus: a device without audio still plays.
    let audio = capture.is_none()
        && std::env::var("WORLDTRIP_MUTE").map_or(true, |v| v != "1")
        && unsafe {
            ffi::InitAudioDevice();
            ffi::IsAudioDeviceReady()
        };
    if let Err(e) = assets::load(audio) {
        eprintln!("worldtrip: {e}");
        unsafe { ffi::CloseWindow() };
        std::process::exit(1);
    }

    let mut controls = input::Controls::new();
    let save = if capture.is_some() { save::Save::scratch() } else { save::Save::load() };
    let mut app = App::new(save, assets::get().map.clone(), &controls);
    app.autopilot = std::env::var("WORLDTRIP_AUTOPILOT").is_ok_and(|v| v == "1");
    let mut frames_left = capture.as_ref().map(|_| setup_capture(&mut app, &controls));

    #[cfg(target_os = "macos")]
    let mut last_shake = (0.0, 0.0);
    let start = unsafe { ffi::GetTime() };
    while !unsafe { ffi::WindowShouldClose() } {
        let dt = if capture.is_some() { 1.0 / 60.0 } else { unsafe { ffi::GetFrameTime() }.min(0.1) };
        let view = gfx::begin_frame();
        let now = unsafe { ffi::GetTime() } - start;
        controls.poll(dt, now);
        #[cfg(target_os = "macos")]
        {
            controls.map_click = None;
            if capture.is_none() && unsafe { ffi::IsWindowFocused() && ffi::IsMouseButtonPressed(0) } {
                let p = unsafe { ffi::GetMousePosition() };
                // GLFW mouse coordinates are window points, View is in framebuffer pixels.
                let sx = unsafe { ffi::GetRenderWidth() as f32 / ffi::GetScreenWidth().max(1) as f32 };
                let sy = unsafe { ffi::GetRenderHeight() as f32 / ffi::GetScreenHeight().max(1) as f32 };
                controls.map_click = view.canvas_point((p.x * sx, p.y * sy), last_shake);
            }
        }
        // Pause the walk while the window is in the background.
        let focused = KMS || capture.is_some() || unsafe { ffi::IsWindowFocused() };
        if !focused && app.screen == Screen::World && app.paused.is_none() {
            app.paused = Some(0);
        }
        if capture.is_none() || frames_left.is_some_and(|n| n > 1) {
            app.update(dt, &controls);
        }
        let shake = app.fx.offset();
        #[cfg(target_os = "macos")]
        {
            last_shake = shake;
        }
        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(gfx::rgb(0x1E1812));
            ffi::BeginMode2D(gfx::camera(view, shake));
        }
        screens::draw(&app);
        unsafe { ffi::EndMode2D() };
        gfx::letterbox(view, gfx::rgb(0x1E1812));
        if let (Some(path), Some(n)) = (&capture, &mut frames_left) {
            *n -= 1;
            if *n == 0 {
                unsafe {
                    ffi::rlDrawRenderBatchActive();
                    let image = ffi::LoadImageFromScreen();
                    if let Ok(c) = CString::new(path.as_str()) {
                        ffi::ExportImage(image, c.as_ptr());
                    }
                    ffi::UnloadImage(image);
                    ffi::EndDrawing();
                }
                break;
            }
        }
        unsafe { ffi::EndDrawing() };
    }
    if capture.is_none() && app.world.is_some() {
        app.persist();
    }
    unsafe { ffi::CloseWindow() };
}

/// Walks the traveller toward a site for up to `secs` seconds, stopping beside it.
fn walk_to(app: &mut App, key: &str, secs: f32) {
    let Some(w) = &mut app.world else { return };
    let Some(i) = w.site_index(key) else { return };
    let target = w.sites[i].pos();
    for _ in 0..(secs * 60.0) as usize {
        let (dx, dy) = (world::map::dx(w.pos.0, target.0), target.1 - w.pos.1);
        let d = dx.hypot(dy);
        if d < 1.0 {
            break;
        }
        w.update(1.0 / 60.0, (dx / d, dy / d));
    }
}

/// Puts the app in the scene a capture asks for. Returns the frames to draw first.
fn setup_capture(app: &mut App, c: &input::Controls) -> u32 {
    let scene = std::env::var("WORLDTRIP_SCENE").unwrap_or_else(|_| "world".into());
    let seed: u64 = env_num("WORLDTRIP_SEED").unwrap_or(7);
    let at: Option<f32> = env_num("WORLDTRIP_AT");
    app.fx.time = 0.0;
    if scene == "title" || scene == "icon" {
        app.icon = scene == "icon";
        app.go(Screen::Title);
        return 30;
    }
    if matches!(scene.as_str(), "naples" | "aqueduct") {
        app.open_naples();
    } else {
        app.new_journey(Some(seed));
    }
    let settle = |app: &mut App, secs: f32| {
        if let Some(w) = &mut app.world {
            for _ in 0..(secs * 60.0) as usize {
                w.update(1.0 / 60.0, (0.0, 0.0));
            }
        }
    };
    match scene.as_str() {
        "reveal" => {
            // A moment into the ink spreading from the spawn; the last
            // frames are drawn, so text atlases settle too.
            app.fx.clear();
            let frames = 15;
            let at = at.unwrap_or(0.6) - frames as f32 / 60.0;
            for _ in 0..(at.max(0.0) * 60.0) as usize {
                app.update(1.0 / 60.0, c);
            }
            return frames + 1;
        }
        "ink-walk" | "ink-ride" => {
            // Deterministic capture route: walk east, diagonally, stop, then retrace.
            // Start on dry ink so the leading edge is separate from spawn reveal.
            settle(app, 3.0);
            if let Some(w) = &mut app.world {
                if scene == "ink-ride" {
                    // Capture in the scratch journey, using the real reward and mount.
                    if let Some(i) = w.site_index("sunstone") {
                        w.solve(i);
                        let _ = w.craft("horse");
                    }
                }
                let diag = std::f32::consts::FRAC_1_SQRT_2;
                for frame in 0..(at.unwrap_or(3.0).clamp(0.0, 14.0) * 60.0).round() as u32 {
                    let dir = match frame / 60 {
                        0..=3 => (1.0, 0.0),
                        4..=6 => (diag, diag),
                        7..=9 => (0.0, 0.0),
                        _ => (-diag, -diag),
                    };
                    w.update(1.0 / 60.0, dir);
                }
            }
            app.fx.clear();
            app.fade = 0.0;
            return 2; // one warm-up draw for glyphs before reading the framebuffer
        }
        "world" | "naples" => {
            let key = if scene == "naples" { world::naples::AQUEDUCT } else { "waystone" };
            walk_to(app, key, at.unwrap_or(4.0));
            settle(app, 0.6);
        }
        "puzzle" | "aqueduct" => {
            let key = if scene == "aqueduct" { world::naples::AQUEDUCT } else { "sunstone" };
            walk_to(app, key, 60.0);
            settle(app, 1.0);
            app.fx.clear();
            // Use the stone, then turn a few rings toward the solution.
            app.autopilot = true;
            for _ in 0..90 {
                app.update(1.0 / 60.0, c);
                if app.screen == Screen::Puzzle {
                    break;
                }
            }
            app.autopilot = false;
            if let Some(run) = &mut app.puzzle {
                for _ in 0..at.map_or(2, |a| a as usize) {
                    if let Some(input) = run.puzzle.autopilot() {
                        run.puzzle.update(1.0 / 60.0, input);
                    }
                }
                run.puzzle.take_moves();
            }
        }
        "atlas" | "workshop" | "codex" => {
            // Solve the stone and light the waystone on the way.
            walk_to(app, "sunstone", 60.0);
            if let Some(w) = &mut app.world {
                if let Some(i) = w.site_index("sunstone") {
                    w.solve(i);
                }
            }
            walk_to(app, "waystone", 60.0);
            if let Some(w) = &mut app.world {
                if let Some(i) = w.site_index("waystone") {
                    w.light(i);
                    w.events.clear();
                }
            }
            settle(app, 2.0);
            match scene.as_str() {
                "atlas" => {
                    app.go(Screen::Atlas);
                    app.atlas_zoom = env_num("WORLDTRIP_ZOOM").unwrap_or(0);
                    app.atlas_sel = 0;
                }
                "workshop" => app.go(Screen::Workshop),
                _ => app.go(Screen::Codex),
            }
        }
        other => eprintln!("worldtrip: unknown scene {other}"),
    }
    app.fx.clear();
    // A few frames for fades and text atlases to settle.
    30
}
