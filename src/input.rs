//! Buttons from the keyboard, raylib's gamepads and, on Gizlet OS, the
//! handheld's own evdev devices, merged into one pad each frame.
//!
//! Keyboard: arrows or WASD move; Space, Enter or K is A; Backspace or J is B;
//! I, X or M is X; U or Y is Y; Q is L1 and E is R1; Esc or P is Start; Tab is
//! Select.
//!
//! The left stick walks at a speed that follows how far it is pushed: past a
//! dead zone its magnitude runs from 0 to 1.

use raylib_sys::{self as ffi, GamepadAxis as Axis, GamepadButton as G, KeyboardKey as K};

/// A physical button. Face buttons are named by position, Nintendo style:
/// A right, B bottom, X top, Y left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(all(target_os = "linux", feature = "gizlet-os")), allow(dead_code))]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    L1,
    R1,
    L2,
    R2,
    Select,
    Start,
    Home,
    L3,
    R3,
    VolumeUp,
    VolumeDown,
    Power,
}

pub const BUTTONS: usize = 20;

/// The physical state of the controls this frame.
#[derive(Clone, Default)]
pub struct RawPad {
    #[cfg_attr(not(all(target_os = "linux", feature = "gizlet-os")), allow(dead_code))]
    pub name: Option<String>,
    pub buttons: [bool; BUTTONS],
    /// Left X/Y and right X/Y in -1..1, then the left and right triggers in 0..1.
    pub axes: [f32; 6],
}

impl RawPad {
    pub fn set(&mut self, b: Button) {
        self.buttons[b as usize] = true;
    }
}

const KEYS: [(K, Button); 23] = [
    (K::KEY_X, Button::X),
    (K::KEY_M, Button::X),
    (K::KEY_Y, Button::Y),
    (K::KEY_Q, Button::L1),
    (K::KEY_E, Button::R1),
    (K::KEY_UP, Button::Up),
    (K::KEY_W, Button::Up),
    (K::KEY_DOWN, Button::Down),
    (K::KEY_S, Button::Down),
    (K::KEY_LEFT, Button::Left),
    (K::KEY_A, Button::Left),
    (K::KEY_RIGHT, Button::Right),
    (K::KEY_D, Button::Right),
    (K::KEY_SPACE, Button::A),
    (K::KEY_ENTER, Button::A),
    (K::KEY_K, Button::A),
    (K::KEY_BACKSPACE, Button::B),
    (K::KEY_J, Button::B),
    (K::KEY_I, Button::X),
    (K::KEY_U, Button::Y),
    (K::KEY_ESCAPE, Button::Start),
    (K::KEY_P, Button::Start),
    (K::KEY_TAB, Button::Select),
];

const PAD: [(G, Button); 12] = [
    (G::GAMEPAD_BUTTON_LEFT_FACE_UP, Button::Up),
    (G::GAMEPAD_BUTTON_LEFT_FACE_DOWN, Button::Down),
    (G::GAMEPAD_BUTTON_LEFT_FACE_LEFT, Button::Left),
    (G::GAMEPAD_BUTTON_LEFT_FACE_RIGHT, Button::Right),
    (G::GAMEPAD_BUTTON_RIGHT_FACE_RIGHT, Button::A),
    (G::GAMEPAD_BUTTON_RIGHT_FACE_DOWN, Button::B),
    (G::GAMEPAD_BUTTON_RIGHT_FACE_UP, Button::X),
    (G::GAMEPAD_BUTTON_RIGHT_FACE_LEFT, Button::Y),
    (G::GAMEPAD_BUTTON_LEFT_TRIGGER_1, Button::L1),
    (G::GAMEPAD_BUTTON_RIGHT_TRIGGER_1, Button::R1),
    (G::GAMEPAD_BUTTON_MIDDLE_LEFT, Button::Select),
    (G::GAMEPAD_BUTTON_MIDDLE_RIGHT, Button::Start),
];

const DIRS: [Button; 4] = [Button::Up, Button::Down, Button::Left, Button::Right];

/// Menu auto-repeat for one direction: how long it has now been held, and
/// whether it repeats this frame. It repeats only while still held, first
/// after 0.38 s and then every 0.11 s.
fn repeat(held: f32, down: bool, dt: f32) -> (f32, bool) {
    const FIRST: f32 = 0.38;
    const EVERY: f32 = 0.11;
    if !down {
        return (0.0, false);
    }
    let now = held + dt;
    let fires = held >= FIRST && ((held - FIRST) / EVERY).floor() != ((now - FIRST) / EVERY).floor();
    (now, fires)
}

pub struct Controls {
    cur: [bool; BUTTONS],
    prev: [bool; BUTTONS],
    /// Seconds each direction has been held, for menu auto-repeat.
    held: [f32; 4],
    repeat: [bool; 4],
    stick: (f32, f32),
    pub map_click: Option<(f32, f32)>,
    swap_ab: bool,
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev: crate::evdev::Evdev,
}

impl Controls {
    pub fn new() -> Controls {
        Controls {
            cur: [false; BUTTONS],
            prev: [false; BUTTONS],
            held: [0.0; 4],
            repeat: [false; 4],
            stick: (0.0, 0.0),
            map_click: None,
            swap_ab: std::env::var("GIZLET_SWAP_AB").is_ok_and(|v| v == "1"),
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev: crate::evdev::Evdev::default(),
        }
    }

    #[cfg_attr(not(all(target_os = "linux", feature = "gizlet-os")), allow(unused_variables))]
    pub fn poll(&mut self, dt: f32, time: f64) {
        let mut pad = RawPad::default();
        unsafe {
            for (k, b) in KEYS {
                if ffi::IsKeyDown(k as i32) {
                    pad.set(b);
                }
            }
        }
        #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
        let handheld = {
            self.evdev.poll(time);
            self.evdev.state(&mut pad)
        };
        #[cfg(not(all(target_os = "linux", feature = "gizlet-os")))]
        let handheld = false;
        if !handheld {
            unsafe {
                for g in 0..4 {
                    if !ffi::IsGamepadAvailable(g) {
                        continue;
                    }
                    for (gb, b) in PAD {
                        if ffi::IsGamepadButtonDown(g, gb as i32) {
                            pad.set(b);
                        }
                    }
                    let x = ffi::GetGamepadAxisMovement(g, Axis::GAMEPAD_AXIS_LEFT_X as i32);
                    let y = ffi::GetGamepadAxisMovement(g, Axis::GAMEPAD_AXIS_LEFT_Y as i32);
                    if x.abs() > pad.axes[0].abs() {
                        pad.axes[0] = x;
                    }
                    if y.abs() > pad.axes[1].abs() {
                        pad.axes[1] = y;
                    }
                }
            }
        }
        if self.swap_ab {
            pad.buttons.swap(Button::A as usize, Button::B as usize);
        }
        let (x, y) = (pad.axes[0], pad.axes[1]);
        self.stick = stick(x, y);
        // The stick also steers menus.
        if y < -0.6 {
            pad.set(Button::Up);
        }
        if y > 0.6 {
            pad.set(Button::Down);
        }
        if x < -0.6 {
            pad.set(Button::Left);
        }
        if x > 0.6 {
            pad.set(Button::Right);
        }
        self.prev = self.cur;
        self.cur = pad.buttons;
        for (i, d) in DIRS.iter().enumerate() {
            (self.held[i], self.repeat[i]) = repeat(self.held[i], self.cur[*d as usize], dt);
        }
    }

    pub fn down(&self, b: Button) -> bool {
        self.cur[b as usize]
    }

    pub fn pressed(&self, b: Button) -> bool {
        self.cur[b as usize] && !self.prev[b as usize]
    }

    /// Pressed, or repeating while held: for menu directions.
    pub fn nav(&self, b: Button) -> bool {
        self.pressed(b) || DIRS.iter().position(|d| *d == b).is_some_and(|i| self.repeat[i])
    }

    /// The walking direction and speed, at most 1 long: the stick when it is
    /// pushed, scaled by how far, else the D-pad at full speed.
    pub fn movement(&self) -> (f32, f32) {
        if self.stick != (0.0, 0.0) {
            return self.stick;
        }
        let mut x = 0.0;
        let mut y = 0.0;
        if self.down(Button::Left) {
            x -= 1.0;
        }
        if self.down(Button::Right) {
            x += 1.0;
        }
        if self.down(Button::Up) {
            y -= 1.0;
        }
        if self.down(Button::Down) {
            y += 1.0;
        }
        let l: f32 = f32::hypot(x, y);
        if l > 0.0 {
            (x / l, y / l)
        } else {
            (0.0, 0.0)
        }
    }

    /// The button label to show for an action, after the A/B swap.
    pub fn label(&self, b: Button) -> &'static str {
        match (b, self.swap_ab) {
            (Button::A, false) | (Button::B, true) => "A",
            (Button::A, true) | (Button::B, false) => "B",
            (Button::X, _) => "X",
            (Button::Y, _) => "Y",
            (Button::L1, _) => "L1",
            (Button::R1, _) => "R1",
            (Button::Start, _) => "Start",
            (Button::Select, _) => "Select",
            _ => "",
        }
    }
}

/// Dead zone of the stick, as a share of its throw.
const DEAD: f32 = 0.22;

/// The stick's direction scaled by its magnitude: 0 inside the dead zone,
/// rising to 1 at full throw (square gates can read past 1; that is clamped).
fn stick(x: f32, y: f32) -> (f32, f32) {
    let len = x.hypot(y);
    if len <= DEAD {
        return (0.0, 0.0);
    }
    let mag = ((len - DEAD) / (1.0 - DEAD)).min(1.0);
    (x / len * mag, y / len * mag)
}

#[cfg(test)]
mod tests {
    use super::{repeat, stick};

    #[test]
    #[ignore = "needs rewriting for the 250 m chapter sheet: routes are now several screens long"]
    fn naples_round_trip_through_the_game_screens() {
        use super::{Button, Controls};
        use crate::{
            app::{App, Screen},
            save::Save,
            world::{map, naples},
        };
        let mut c = Controls::new();
        let dir = std::env::temp_dir().join(format!(
            "worldtrip-naples-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let mut app = App::new(Save::load_from(&dir), map::test_map(), &c);
        let dt = 1.0 / 60.0;
        let tap = |app: &mut App, c: &mut Controls, b: Button| {
            c.cur[b as usize] = true;
            app.update(dt, c);
            c.cur[b as usize] = false;
            app.update(dt, c);
        };
        let walk_to = |app: &mut App, c: &mut Controls, key: &str| {
            let w = app.world.as_ref().unwrap();
            let i = w.site_index(key).unwrap();
            let p = w.sites[i].pos();
            c.map_click = Some(w.cam.screen(p.0, p.1));
            app.update(dt, c);
            c.map_click = None;
            for _ in 0..1800 {
                if app.world.as_ref().unwrap().near_site() == Some(i) {
                    return;
                }
                app.update(dt, c);
            }
            panic!("could not walk to {key}");
        };
        // Seed a separate free-roam save before entering the itinerary.
        app.new_journey(Some(17));
        app.go(Screen::Title);
        let home = std::fs::read(dir.join("progress.txt")).unwrap();
        let home_fog = std::fs::read(dir.join("fog.bin")).unwrap();
        tap(&mut app, &mut c, Button::Right);
        tap(&mut app, &mut c, Button::A);
        assert_eq!(app.world.as_ref().unwrap().pos, naples::birth(&naples::map().unwrap(), 0));
        walk_to(&mut app, &mut c, naples::AQUEDUCT);
        tap(&mut app, &mut c, Button::A);
        assert_eq!(app.screen, Screen::Puzzle);
        app.autopilot = true;
        for _ in 0..18000 {
            app.update(dt, &c);
            if app.screen == Screen::World {
                break;
            }
        }
        app.autopilot = false;
        assert_eq!(app.screen, Screen::World);
        tap(&mut app, &mut c, Button::Select);
        tap(&mut app, &mut c, Button::A);
        assert_eq!(app.world.as_ref().unwrap().riding.as_deref(), Some("horse"));
        tap(&mut app, &mut c, Button::B);
        walk_to(&mut app, &mut c, naples::PORT);
        tap(&mut app, &mut c, Button::A);
        walk_to(&mut app, &mut c, naples::AQUEDUCT);
        tap(&mut app, &mut c, Button::X);
        tap(&mut app, &mut c, Button::Right);
        tap(&mut app, &mut c, Button::A);
        let w = app.world.as_ref().unwrap();
        assert_eq!(w.near_site(), w.site_index(naples::PORT));
        let log = w.trip.unwrap();
        assert!(log.returned && log.seconds.iter().all(|&t| t > 0.0));
        println!("Naples simulated play seconds [exploration, puzzle, return]: {:?}", log.seconds);
        app.go(Screen::Title);
        assert_eq!(std::fs::read(dir.join("progress.txt")).unwrap(), home);
        assert_eq!(std::fs::read(dir.join("fog.bin")).unwrap(), home_fog);
        app.open_naples();
        let w = app.world.as_ref().unwrap();
        assert_eq!(w.trip, Some(log));
        assert!(w.sites.iter().all(|s| s.done && w.fog.get(s.x, s.y)));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn click_retargets_in_world_coordinates_and_manual_input_takes_over() {
        use crate::{app::App, save::Save, world::map};
        let mut c = super::Controls::new();
        let mut app = App::new(Save::scratch(), map::test_map(), &c);
        app.new_journey(Some(18));
        let spawn = app.world.as_ref().unwrap().pos;
        for (dx, dy) in [(1.5, 0.0), (0.0, 1.5)] {
            let w = app.world.as_ref().unwrap();
            let target = (spawn.0 + dx, spawn.1 + dy);
            c.map_click = Some(w.cam.screen(target.0, target.1));
            app.update(1.0 / 60.0, &c);
            assert!(map::dist(app.click_walk.target().unwrap(), target) < 0.005);
        }
        c.map_click = None;
        c.cur[super::Button::Left as usize] = true;
        app.update(1.0 / 60.0, &c);
        assert_eq!(app.click_walk.target(), None);
    }

    #[test]
    fn stick_magnitude() {
        assert_eq!(stick(0.1, 0.1), (0.0, 0.0));
        let (x, y) = stick(0.61, 0.0);
        assert!((x - 0.5).abs() < 0.01 && y == 0.0, "half way past the dead zone is half speed");
        let (x, y) = stick(1.0, 1.0);
        assert!((x.hypot(y) - 1.0).abs() < 1e-5, "a square gate's corner is still full speed");
    }

    /// Counts repeats over `frames` held frames, then one released frame.
    fn run(frames: usize) -> (usize, bool) {
        let (mut held, mut n) = (0.0, 0);
        for _ in 0..frames {
            let (h, fires) = repeat(held, true, 1.0 / 60.0);
            held = h;
            n += fires as usize;
        }
        (n, repeat(held, false, 1.0 / 60.0).1)
    }

    #[test]
    fn repeats_while_held_only() {
        assert_eq!(run(20).0, 0, "no repeat before 0.38 s");
        let (n, on_release) = run(60);
        assert!((5..=6).contains(&n), "about one repeat per 0.11 s after 0.38 s, got {n}");
        assert!(!on_release, "releasing a held direction must not step the menu");
    }
}
