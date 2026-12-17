//! Mouse and keyboard as a pad, from `bindings.ini` (`LARP_MNK_BINDINGS`,
//! the file's path; unset or a file that does not read: off). Ported from
//! Darner's `mnk.rs` (v2026.12.04.01): keys and mouse buttons press the
//! pad's buttons, triggers and left stick as the file binds them; the
//! mouse's motion is the right stick (the cursor kept at the window's
//! centre and hidden while the game window has the focus); each wheel notch
//! is a short press of `WheelUp` or `WheelDown`.
//!
//! Keys are read from the keyboard state the poll already has, so the F10
//! menu, which takes the keys while open, takes these too; the mouse's look
//! rests while it is open.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

use super::menumouse::UiMode;
use super::{
    A, B, DOWN, KeyState, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadState, RIGHT, RIGHT_SHOULDER, RIGHT_STICK, UP,
    VIEW, X, Y,
};

/// The settings menu (F10) takes the input: the mouse rests and the cursor
/// is left free. Set by the poll (`menu_input`).
pub(super) static MENU_OPEN: AtomicBool = AtomicBool::new(false);

/// The mouse is locked out of the game (`MouseLock` in bindings.ini toggles
/// it): no look, buttons, wheel or menu cursor, and the cursor free to leave
/// the window. Keys still play.
static MOUSE_LOCKED: AtomicBool = AtomicBool::new(false);

/// Whether the mouse is locked out of the game.
pub(crate) fn mouse_locked() -> bool {
    MOUSE_LOCKED.load(Relaxed)
}

/// Whether `vk` names a mouse button (`Mouse1`..`Mouse5` are the virtual
/// keys 1, 2, 4, 5 and 6).
fn is_mouse_button(vk: u8) -> bool {
    matches!(vk, 1..=6)
}

/// The mouse buttons the window's message loop has seen down, a bit per
/// virtual key: a press the 8 ms poll races with is still seen, and a
/// release is the real button-up.
static LATCHED: AtomicU32 = AtomicU32::new(0);

fn latched(vk: u8) -> bool {
    LATCHED.load(Relaxed) & (1 << vk) != 0
}

/// Forgets every button: the focus is gone, so no button-up is coming.
pub(crate) fn forget_buttons() {
    LATCHED.store(0, Relaxed);
}

/// A mouse message from the window's loop. Returns whether it was a button's.
pub(crate) fn note_button(message: u32, wparam: usize) -> bool {
    let (vk, held) = match message {
        wm::WM_LBUTTONDOWN => (1u8, true),
        wm::WM_LBUTTONUP => (1u8, false),
        wm::WM_RBUTTONDOWN => (2, true),
        wm::WM_RBUTTONUP => (2, false),
        wm::WM_MBUTTONDOWN => (4, true),
        wm::WM_MBUTTONUP => (4, false),
        // The high word of `wparam`: XBUTTON1 is Mouse4, XBUTTON2 Mouse5.
        wm::WM_XBUTTONDOWN | wm::WM_XBUTTONUP => {
            let which = ((wparam >> 16) & 0xffff) as u16;
            (if which == 2 { 6 } else { 5 }, message == wm::WM_XBUTTONDOWN)
        }
        _ => return false,
    };
    if held {
        LATCHED.fetch_or(1 << vk, Relaxed);
    } else {
        LATCHED.fetch_and(!(1 << vk), Relaxed);
    }
    true
}

const BUTTONS: &[(&str, u32)] = &[
    ("A", A),
    ("B", B),
    ("X", X),
    ("Y", Y),
    ("LB", LEFT_SHOULDER),
    ("RB", RIGHT_SHOULDER),
    ("LS", LEFT_STICK),
    ("RS", RIGHT_STICK),
    // Both sticks pressed in at once: the title's Focus (LS + RS) from one key.
    ("Focus", LEFT_STICK | RIGHT_STICK),
    ("Menu", MENU),
    ("View", VIEW),
    ("DpadUp", UP),
    ("DpadDown", DOWN),
    ("DpadLeft", LEFT),
    ("DpadRight", RIGHT),
];
/// The triggers, the left stick's four ways and the right stick's (look,
/// beside the mouse).
const AXES: [&str; 10] =
    ["LT", "RT", "MoveLeft", "MoveRight", "MoveDown", "MoveUp", "LookLeft", "LookRight", "LookDown", "LookUp"];

/// The wheel as two pseudo virtual keys (0x0E and 0x0F are unassigned).
const WHEEL_UP: u8 = 0x0E;
const WHEEL_DOWN: u8 = 0x0F;
/// One notch, as `WM_MOUSEWHEEL` counts.
const WHEEL_DELTA: i32 = 120;
/// A notch presses its key this long, then lets go this long.
const WHEEL_PULSE_MS: u64 = 70;
const WHEEL_GAP_MS: u64 = 40;
/// Notches waiting, at most.
const WHEEL_QUEUE_MAX: usize = 16;

/// Wheel deltas as presses: each whole notch one short press, one after
/// another.
#[derive(Default)]
struct Wheel {
    /// Delta short of a whole notch.
    rest: i32,
    queue: VecDeque<u8>,
    /// The key being pressed, and until when (ms).
    now: Option<(u8, u64)>,
    /// No new press before this (ms).
    free_at: u64,
}

impl Wheel {
    /// A delta (positive: up); a turn the other way drops what was left.
    fn scroll(&mut self, delta: i32) {
        if delta != 0 && self.rest != 0 && (delta < 0) != (self.rest < 0) {
            self.rest = 0;
        }
        self.rest = self.rest.saturating_add(delta);
        let key = if self.rest > 0 { WHEEL_UP } else { WHEEL_DOWN };
        let n = (self.rest / WHEEL_DELTA).unsigned_abs() as usize;
        self.rest %= WHEEL_DELTA;
        for _ in 0..n {
            if self.queue.len() < WHEEL_QUEUE_MAX {
                self.queue.push_back(key);
            }
        }
    }

    /// The pseudo key pressed at `ms`, if any.
    fn poll(&mut self, ms: u64) -> Option<u8> {
        if let Some((key, until)) = self.now {
            if ms < until {
                return Some(key);
            }
            self.now = None;
            self.free_at = until + WHEEL_GAP_MS;
        }
        if ms >= self.free_at
            && let Some(key) = self.queue.pop_front()
        {
            self.now = Some((key, ms + WHEEL_PULSE_MS));
            return Some(key);
        }
        None
    }
}

fn wheel() -> MutexGuard<'static, Wheel> {
    static WHEEL: OnceLock<Mutex<Wheel>> = OnceLock::new();
    WHEEL.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// A `WM_MOUSEWHEEL` delta from the window procedure: counted while mouse
/// and keyboard is on, the window has the focus and F10 is closed.
pub(crate) fn wheel_scroll(hwnd: HWND, delta: i32) {
    if enabled() && MENU_OPEN.load(Relaxed) {
        MENU_WHEEL.fetch_add(delta, Relaxed);
        return;
    }
    if enabled() && !MENU_OPEN.load(Relaxed) && unsafe { wm::GetForegroundWindow() } == hwnd {
        wheel().scroll(delta);
        if !mouse_locked() {
            crate::native_actions::note_wheel(delta);
        }
    }
}

/// The native look's settings (`crate::mouselook`): `NativeAim` (1, or 0
/// for the right stick only), `AimSensitivity` (radians per mouse count,
/// unset: 0.0015), `InvertY` (0 or 1) and `MenuMouse` (1, or 0 for the
/// pad's way on menus and the map).
#[derive(Clone, Copy, Debug)]
pub(crate) struct AimSettings {
    pub native: bool,
    pub sensitivity: Option<f32>,
    pub invert_y: bool,
    pub menus: bool,
}

impl Default for AimSettings {
    fn default() -> Self {
        Self { native: true, sensitivity: None, invert_y: false, menus: true }
    }
}

/// The native look's settings; `None` while mouse and keyboard is off.
pub(crate) fn aim_settings() -> Option<AimSettings> {
    config().map(|b| b.aim)
}

fn flag(input: &str) -> Option<bool> {
    match input.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// (VODKA) The game's own PC actions, wired by `crate::native_actions`:
/// `NativeActions` (on/off), `WheelWeaponSwitch` (the wheel cycles weapons
/// on foot and the weapon wheel's items), and a key each for `Headlights`,
/// `QuickThrow`, `SwitchShoulder`, `Dive` and `VehicleAim` (none: unbound).
/// The Swizz menu can turn the whole and the wheel on or off over the file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NativeActionSettings {
    pub enabled: bool,
    pub wheel_weapon_switch: bool,
    pub headlights: u8,
    pub quick_throw: u8,
    pub switch_shoulder: u8,
    pub dive: u8,
    pub vehicle_aim: u8,
}

impl Default for NativeActionSettings {
    /// larp-swizz: on, the wheel and H, X and Ctrl; quick throw (G is Walk)
    /// and the in-car aim (right click is the handbrake) unbound.
    fn default() -> Self {
        Self { enabled: true, wheel_weapon_switch: true, headlights: b'H', quick_throw: 0, switch_shoulder: b'X', dive: 0xA2, vehicle_aim: 0 }
    }
}

/// Swizz menu overrides of [`NativeActionSettings`]: 0 as the file says, 1 on, 2 off.
static NATIVE_ON: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static NATIVE_WHEEL: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Sets the Swizz menu's overrides (`None`: as bindings.ini says).
pub(crate) fn set_native_overrides(on: Option<bool>, wheel: Option<bool>) {
    let code = |v: Option<bool>| match v { None => 0, Some(true) => 1, Some(false) => 2 };
    NATIVE_ON.store(code(on), Relaxed);
    NATIVE_WHEEL.store(code(wheel), Relaxed);
    if wheel == Some(false) || on == Some(false) {
        crate::native_actions::clear_wheel();
    }
}

/// The native actions' settings; `None` while mouse and keyboard is off.
pub(crate) fn native_action_settings() -> Option<NativeActionSettings> {
    let mut n = config()?.native_actions;
    match NATIVE_ON.load(Relaxed) { 1 => n.enabled = true, 2 => n.enabled = false, _ => {} }
    match NATIVE_WHEEL.load(Relaxed) { 1 => n.wheel_weapon_switch = true, 2 => n.wheel_weapon_switch = false, _ => {} }
    Some(n)
}

/// Whether mouse button `vk` (1..=6) is held in the world for the game.
pub(crate) fn mouse_button_held(vk: u8) -> bool {
    if !is_mouse_button(vk) || MENU_OPEN.load(Relaxed) || mouse_locked() || crate::mouselook::ui_mode() != UiMode::None {
        return false;
    }
    if SWALLOWED.load(Relaxed) & (1 << vk) != 0 {
        return false;
    }
    // SAFETY: plain Win32 query.
    latched(vk) || unsafe { GetAsyncKeyState(i32::from(vk)) } < 0
}

/// F10 is open.
pub(crate) fn menu_open() -> bool {
    MENU_OPEN.load(Relaxed)
}

/// The mouse is let go of (`MouseLock`).
pub(crate) fn user_unlocked() -> bool {
    mouse_locked()
}

/// No forced on-foot mode in larp-swizz.
pub(crate) fn force_on_foot_mode() -> bool {
    false
}

/// The driving layer is on now (the seat as last read).
pub(crate) fn driving_now() -> bool {
    DRIVE_WAS.load(Relaxed) || DRIVE_TOGGLED.load(Relaxed)
}

struct Bindings {
    native_actions: NativeActionSettings,
    buttons: Vec<(u8, u32)>,
    axes: [Vec<u8>; 10],
    sensitivity: f32,
    /// Keys that sprint: the left stick clicked as the player starts moving with one held.
    sprint: Vec<u8>,
    sprint_mode: SprintMode,
    /// What the button prompts show (`Prompts`).
    prompts: PromptMode,
    /// The key that locks the mouse out of the game and back (`MouseLock`).
    mouse_lock: Option<u8>,
    /// Keys held to walk (`Walk`): the movement keys push the stick only
    /// [`Bindings::walk_scale`] of the way.
    walk: Vec<u8>,
    walk_scale: f32,
    /// The driving layer (`Drive.<button or axis> = keys`), on while the key
    /// `DriveToggle` names is toggled on (Caps Lock: its light shows it). A
    /// key bound in it does only that while it is on (W the throttle, not
    /// forward on the stick).
    drive: Layer,
    drive_toggle: Option<u8>,
    /// `DriveAuto`: the driving layer is also on, by itself, while the
    /// player sits in a vehicle's driver's seat (car, bike or boat, not an
    /// aircraft; `crate::vehicle::seat`, build 1.0.2.1).
    drive_auto: bool,
    /// The flying layer (`Fly.<button or axis> = keys`), on in an aircraft's
    /// pilot's seat with `FlyAuto` (larp 1.2.0's flight keys). It wins over
    /// the driving layer.
    fly: Layer,
    fly_auto: bool,
    /// `FlyMouse`: flying, the mouse pushes the left stick (pitch and roll)
    /// instead of looking.
    fly_mouse: bool,
    /// Held, the mouse places the left / right stick, which stays where the
    /// mouse leaves it (`LeftStickDrag`, `RightStickDrag`: slide, drag and
    /// turn puzzles); `DragRange` mouse counts from the centre push it fully.
    left_drag: Vec<u8>,
    right_drag: Vec<u8>,
    drag_range: f32,
    /// `LmbMelee`: on foot and unarmed, the left button also presses X.
    lmb_melee: bool,
    /// `AdsSensitivity`: the look's sensitivity times this while aiming a
    /// weapon on foot (LT held).
    ads: f32,
    aim: AimSettings,
}

/// Keys that do only what a layer binds while it is on.
#[derive(Default, Debug, PartialEq)]
struct Layer {
    buttons: Vec<(u8, u32)>,
    axes: [Vec<u8>; 10],
}

impl Layer {
    fn bound(&self) -> bool {
        !self.buttons.is_empty() || self.axes.iter().any(|k| !k.is_empty())
    }

    /// Whether `vk` is bound in the layer.
    fn has(&self, vk: u8) -> bool {
        self.buttons.iter().any(|(k, _)| *k == vk) || self.axes.iter().any(|keys| keys.contains(&vk))
    }
}

impl Bindings {
    /// Whether the driving layer is on: bound, and either the player in a
    /// driver's seat with `DriveAuto`, or its toggle key's toggle state on
    /// (Caps Lock's light), as the window's thread last read it
    /// ([`note_drive_toggle`]).
    fn driving(&self, seat: Seat) -> bool {
        // (swizz) With DriveAuto the seat is read, and on foot (no seat) the toggle key does
        // nothing: Caps Lock left on would turn W into the throttle, RT, which on foot shoots.
        self.drive.bound()
            && ((self.drive_auto && note_seat(&DRIVE_WAS, seat == Seat::Driver, "driving"))
                || (self.drive_toggle.is_some()
                    && DRIVE_TOGGLED.load(Relaxed)
                    && (!self.drive_auto || seat != Seat::None)))
    }

    /// Whether the flying layer is on: bound, `FlyAuto`, the pilot's seat.
    fn flying(&self, seat: Seat) -> bool {
        self.fly.bound() && self.fly_auto && note_seat(&FLY_WAS, seat == Seat::AircraftPilot, "flying")
    }

    /// Whether `vk` is a puzzle drag key.
    fn drags(&self, vk: u8) -> bool {
        self.left_drag.contains(&vk) || self.right_drag.contains(&vk)
    }

    /// Whether where the player sits matters.
    fn wants_seat(&self) -> bool {
        (self.drive.bound() && self.drive_auto) || (self.fly.bound() && self.fly_auto) || self.wants_weapon()
    }

    /// Whether the weapon in hand matters (`LmbMelee`, `AdsSensitivity`).
    fn wants_weapon(&self) -> bool {
        self.lmb_melee || self.ads != 1.0
    }
}

use crate::vehicle::Seat;

/// The driving layer's toggle key is toggled on (Caps Lock's light).
static DRIVE_TOGGLED: AtomicBool = AtomicBool::new(false);
static DRIVE_WAS: AtomicBool = AtomicBool::new(false);
static FLY_WAS: AtomicBool = AtomicBool::new(false);

/// `on` (the player in the seat a layer wants), said in the log when it
/// changes.
fn note_seat(was: &AtomicBool, on: bool, what: &str) -> bool {
    if was.swap(on, Relaxed) != on {
        tracing::info!(on, "mouse and keyboard: {what} keys {}", if on { "on, in the seat" } else { "off, out of the seat" });
    }
    on
}

/// Reads the driving toggle key's toggle state, on the window's thread
/// (`GetKeyState` is the calling thread's view of the keyboard): at each
/// key message and when the window gets the focus.
fn note_drive_toggle(message: u32) {
    if !matches!(message, wm::WM_KEYDOWN | wm::WM_KEYUP | wm::WM_SYSKEYDOWN | wm::WM_SYSKEYUP | wm::WM_SETFOCUS) {
        return;
    }
    let Some(vk) = config().and_then(|b| b.drive_toggle) else { return };
    // SAFETY: a plain query of this thread's key state.
    let state = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(i32::from(vk)) };
    let on = state & 1 != 0;
    if DRIVE_TOGGLED.swap(on, Relaxed) != on {
        tracing::info!(on, "mouse and keyboard: driving keys {}", if on { "on (Caps Lock)" } else { "off" });
    }
}

fn key(name: &str) -> Option<u8> {
    let name = name.trim().to_ascii_uppercase();
    if name.len() == 1 && name.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(name.as_bytes()[0]);
    }
    if let Some(hex) = name.strip_prefix("0X") {
        return u8::from_str_radix(hex, 16).ok().filter(|v| *v > 0 && *v < 255);
    }
    Some(match name.as_str() {
        "MOUSE1" => 1,
        "MOUSE2" => 2,
        "MOUSE3" => 4,
        "MOUSE4" => 5,
        "MOUSE5" => 6,
        "WHEELUP" => WHEEL_UP,
        "WHEELDOWN" => WHEEL_DOWN,
        "BACKSPACE" => 8,
        "TAB" => 9,
        "ENTER" => 13,
        "SHIFT" => 16,
        "CTRL" => 17,
        "ALT" => 18,
        "ESC" => 27,
        "SPACE" => 32,
        "LEFT" => 37,
        "UP" => 38,
        "RIGHT" => 39,
        "DOWN" => 40,
        "CAPSLOCK" | "CAPS" => 0x14,
        "NUMADD" => 0x6B,
        "NUMSUBTRACT" => 0x6D,
        n if n.len() == 4 && n.starts_with("NUM") && n.as_bytes()[3].is_ascii_digit() => 0x60 + (n.as_bytes()[3] - b'0'),
        "LSHIFT" => 0xA0,
        "LCTRL" => 0xA2,
        // F1 to F24.
        n if n.len() >= 2 && n.starts_with('F') => match n[1..].parse::<u8>() {
            Ok(f @ 1..=24) => 0x6F + f,
            _ => return None,
        },
        _ => return None,
    })
}

fn parse(file: &str) -> Result<Bindings, String> {
    let mut b = Bindings { native_actions: NativeActionSettings::default(), buttons: Vec::new(), axes: Default::default(), sensitivity: 0.045, sprint: Vec::new(), sprint_mode: SprintMode::default(), prompts: PromptMode::default(), mouse_lock: Some(0x77), walk: Vec::new(), walk_scale: 0.5, drive: Layer::default(), drive_toggle: Some(0x14), drive_auto: true, fly: Layer::default(), fly_auto: true, fly_mouse: false, left_drag: Vec::new(), right_drag: Vec::new(), drag_range: 400.0, lmb_melee: false, ads: 1.0, aim: AimSettings::default() };
    for (i, line) in file.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let err = || format!("line {}: {}", i + 1, line);
        let (out, input) = line.split_once('=').ok_or_else(err)?;
        let out = out.trim();
        {
            let unbound = |t: &str| t.trim().is_empty() || t.trim().eq_ignore_ascii_case("none");
            let one = |t: &str| if unbound(t) { Some(0) } else { key(t) };
            let n = &mut b.native_actions;
            let slot = match out.to_ascii_lowercase().as_str() {
                "nativeactions" => { n.enabled = flag(input).ok_or_else(err)?; continue; }
                "wheelweaponswitch" => { n.wheel_weapon_switch = flag(input).ok_or_else(err)?; continue; }
                "headlights" => Some(&mut n.headlights),
                "quickthrow" => Some(&mut n.quick_throw),
                "switchshoulder" => Some(&mut n.switch_shoulder),
                "dive" => Some(&mut n.dive),
                "vehicleaim" => Some(&mut n.vehicle_aim),
                _ => None,
            };
            if let Some(slot) = slot {
                *slot = one(input).ok_or_else(err)?;
                continue;
            }
        }
        if out.eq_ignore_ascii_case("Sensitivity") {
            b.sensitivity =
                input.trim().parse::<f32>().ok().filter(|s| s.is_finite() && *s > 0.0).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("AimSensitivity") {
            b.aim.sensitivity = Some(
                input.trim().parse::<f32>().ok().filter(|s| s.is_finite() && *s > 0.0).ok_or_else(err)?,
            );
            continue;
        }
        if out.eq_ignore_ascii_case("NativeAim") {
            b.aim.native = flag(input).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("MenuMouse") {
            b.aim.menus = flag(input).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("MouseLock") {
            let text = input.trim();
            b.mouse_lock = if text.is_empty() || text.eq_ignore_ascii_case("none") { None } else { Some(key(text).ok_or_else(err)?) };
            continue;
        }
        if out.eq_ignore_ascii_case("Prompts") {
            b.prompts = PromptMode::parse(input).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("SprintMode") {
            b.sprint_mode = SprintMode::parse(input).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("InvertY") {
            b.aim.invert_y = flag(input).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("WalkScale") {
            b.walk_scale =
                input.trim().parse::<f32>().ok().filter(|s| (0.05..=1.0).contains(s)).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("DriveAuto") {
            // The words the launcher's check takes for a flag (Package.cs `Flag`).
            b.drive_auto = match input.trim().to_ascii_lowercase().as_str() {
                "1" | "on" | "true" | "yes" => true,
                "0" | "off" | "false" | "no" => false,
                _ => return Err(err()),
            };
            continue;
        }
        if out.eq_ignore_ascii_case("DriveToggle") {
            let text = input.trim();
            b.drive_toggle = if text.is_empty() || text.eq_ignore_ascii_case("none") { None } else { Some(key(text).ok_or_else(err)?) };
            continue;
        }
        if out.eq_ignore_ascii_case("FlyAuto") {
            b.fly_auto = flag(input).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("FlyMouse") {
            b.fly_mouse = flag(input).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("LmbMelee") {
            b.lmb_melee = flag(input).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("DragRange") {
            b.drag_range =
                input.trim().parse::<f32>().ok().filter(|s| (20.0..=5000.0).contains(s)).ok_or_else(err)?;
            continue;
        }
        if out.eq_ignore_ascii_case("AdsSensitivity") {
            b.ads = input.trim().parse::<f32>().ok().filter(|s| (0.1..=2.0).contains(s)).ok_or_else(err)?;
            continue;
        }
        // An empty list binds nothing (`LeftStickDrag =`).
        let keys = input
            .split(',')
            .filter(|k| !k.trim().is_empty() && !k.trim().eq_ignore_ascii_case("none"))
            .map(|k| key(k).ok_or_else(err))
            .collect::<Result<Vec<_>, _>>()?;
        let prefixed = |p: &str| out.get(..p.len()).filter(|h| h.eq_ignore_ascii_case(p)).map(|_| &out[p.len()..]);
        let layer = match (prefixed("Drive."), prefixed("Fly.")) {
            (Some(control), _) => Some((&mut b.drive, control)),
            (_, Some(control)) => Some((&mut b.fly, control)),
            _ => None,
        };
        if let Some((layer, control)) = layer {
            if let Some((_, bit)) = BUTTONS.iter().find(|(name, _)| name.eq_ignore_ascii_case(control)) {
                layer.buttons.extend(keys.into_iter().map(|k| (k, *bit)));
            } else {
                let index = AXES.iter().position(|s| s.eq_ignore_ascii_case(control)).ok_or_else(err)?;
                layer.axes[index].extend(keys);
            }
        } else if out.eq_ignore_ascii_case("LeftStickDrag") {
            b.left_drag.extend(keys);
        } else if out.eq_ignore_ascii_case("RightStickDrag") {
            b.right_drag.extend(keys);
        } else if out.eq_ignore_ascii_case("Walk") {
            b.walk.extend(keys);
        } else if out.eq_ignore_ascii_case("Sprint") {
            b.sprint.extend(keys);
        } else if let Some((_, bit)) = BUTTONS.iter().find(|(name, _)| name.eq_ignore_ascii_case(out)) {
            b.buttons.extend(keys.into_iter().map(|k| (k, *bit)));
        } else {
            let index = AXES.iter().position(|s| s.eq_ignore_ascii_case(out)).ok_or_else(err)?;
            b.axes[index].extend(keys);
        }
    }
    Ok(b)
}

/// The package's bindings.ini as shipped.
pub(crate) const DEFAULT_BINDINGS: &str = include_str!("bindings.ini");

/// The bindings file this run reads (`LARP_MNK_BINDINGS`), if any.
pub(crate) fn bindings_path() -> Option<std::path::PathBuf> {
    std::env::var_os("LARP_MNK_BINDINGS").map(Into::into)
}

/// Whether larp reads `text` as bindings; the refused line if not.
pub(crate) fn check_bindings(text: &str) -> Result<(), String> {
    parse(text).map(|_| ())
}

/// The wheel while F10 is open (the Controls page binds it).
pub(crate) static MENU_WHEEL: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub(crate) const WHEEL_UP_KEY: u8 = WHEEL_UP;
pub(crate) const WHEEL_DOWN_KEY: u8 = WHEEL_DOWN;

/// The name bindings.ini takes for virtual key `vk` ([`key`] reads it back).
pub(crate) fn key_name(vk: u8) -> String {
    match vk {
        b'A'..=b'Z' | b'0'..=b'9' => (vk as char).to_string(),
        1 => "Mouse1".into(),
        2 => "Mouse2".into(),
        4 => "Mouse3".into(),
        5 => "Mouse4".into(),
        6 => "Mouse5".into(),
        WHEEL_UP => "WheelUp".into(),
        WHEEL_DOWN => "WheelDown".into(),
        8 => "Backspace".into(),
        9 => "Tab".into(),
        13 => "Enter".into(),
        16 => "Shift".into(),
        17 => "Ctrl".into(),
        18 => "Alt".into(),
        27 => "Esc".into(),
        32 => "Space".into(),
        37 => "Left".into(),
        38 => "Up".into(),
        39 => "Right".into(),
        40 => "Down".into(),
        0x14 => "CapsLock".into(),
        0x6B => "NumAdd".into(),
        0x6D => "NumSubtract".into(),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0xA0 => "LShift".into(),
        0xA2 => "LCtrl".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        _ => format!("0x{vk:02X}"),
    }
}

/// Whether bindings.ini line `line` sets `name` (not a comment).
fn line_sets(line: &str, name: &str) -> Option<String> {
    let text = line.split('#').next().unwrap_or("");
    let (out, input) = text.split_once('=')?;
    out.trim().eq_ignore_ascii_case(name).then(|| input.trim().to_owned())
}

/// The keys bindings.ini gives `name` now, as written (lines of the same
/// name joined); `None` without the file or the name.
pub(crate) fn binding_text(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(bindings_path()?).ok()?;
    let found: Vec<String> = text.lines().filter_map(|l| line_sets(l, name)).filter(|v| !v.is_empty()).collect();
    (!found.is_empty()).then(|| found.join(", "))
}

/// Sets `name = value` in bindings.ini (the first line of that name, the
/// others of it taken out; a new line at the end without one), and reads
/// the file again so it plays at once. Refused, the file unchanged, when
/// larp would not read the result.
pub(crate) fn set_binding(name: &str, value: &str) -> Result<(), String> {
    let path = bindings_path().ok_or("no bindings.ini this run")?;
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let crlf = text.contains("\r\n");
    let mut out = Vec::new();
    let mut done = false;
    for line in text.lines() {
        if line_sets(line, name).is_some() {
            if !done {
                out.push(format!("{name} = {value}"));
                done = true;
            }
            continue;
        }
        out.push(line.to_owned());
    }
    if !done {
        out.push(format!("{name} = {value}"));
    }
    let mut new = out.join(if crlf { "\r\n" } else { "\n" });
    new.push_str(if crlf { "\r\n" } else { "\n" });
    parse(&new).map_err(|e| format!("larp would not read it ({e})"))?;
    let _ = std::fs::copy(&path, path.with_extension("ini.before-menu"));
    std::fs::write(&path, new).map_err(|e| e.to_string())?;
    reload()
}

/// The bindings, read at the first use (`LARP_MNK_BINDINGS`); `None`: off.
/// [`reload`] reads the file again while the game runs (the Swizz menu's
/// "Reload bindings.ini"): each reading is kept for the run (a few KB), so a
/// reference taken before stays good.
fn config() -> Option<&'static Bindings> {
    static FIRST: OnceLock<()> = OnceLock::new();
    FIRST.get_or_init(|| {
        if let Some(b) = read_bindings(true) {
            LIVE.store(Box::into_raw(Box::new(b)), Relaxed);
        }
    });
    let at = LIVE.load(std::sync::atomic::Ordering::Acquire);
    // SAFETY: set only from a leaked box, never freed.
    (!at.is_null()).then(|| unsafe { &*at })
}

static LIVE: std::sync::atomic::AtomicPtr<Bindings> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

fn read_bindings(first: bool) -> Option<Bindings> {
    let file = std::env::var_os("LARP_MNK_BINDINGS")?;
    match std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|s| parse(&s)) {
        Ok(b) => {
            tracing::info!(
                file = %std::path::Path::new(&file).display(),
                buttons = b.buttons.len(),
                sensitivity = b.sensitivity,
                sprint = ?b.sprint_mode,
                "mouse and keyboard: on, as bindings.ini binds them{}",
                if first { "" } else { " (read again)" }
            );
            Some(b)
        }
        Err(e) => {
            tracing::warn!("mouse and keyboard: {} bindings.ini does not read: {e}", if first { "off," } else { "kept as before," });
            None
        }
    }
}

/// Reads bindings.ini again while the game runs: Ok with what changed
/// takes effect at once (keys, sensitivity, native actions), Err with the
/// line refused (the bindings stay as they were). Mouse and keyboard must
/// have been on at the start.
pub(crate) fn reload() -> Result<(), String> {
    if config().is_none() {
        return Err("mouse and keyboard is off (no bindings.ini at the start)".into());
    }
    let file = std::env::var_os("LARP_MNK_BINDINGS").ok_or("no LARP_MNK_BINDINGS")?;
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let b = parse(&text)?;
    LIVE.store(Box::into_raw(Box::new(b)), std::sync::atomic::Ordering::Release);
    forget_buttons();
    *wheel() = Wheel::default();
    crate::native_actions::clear_wheel();
    if let Some(aim) = aim_settings() {
        crate::mouselook::set_aim(aim.sensitivity, aim.invert_y);
    }
    tracing::info!("mouse and keyboard: bindings.ini read again");
    Ok(())
}

pub(crate) fn enabled() -> bool {
    config().is_some()
}

/// The cursor is hidden: mouse and keyboard on, F10 closed, the cursor held
/// at the window's centre for the look.
pub(crate) fn hides_cursor() -> bool {
    enabled()
        && !MENU_OPEN.load(Relaxed)
        && !mouse_locked()
        && (crate::mouselook::captured() || mouse().centered || super::pad_last())
}

#[derive(Default)]
struct Mouse {
    window: usize,
    velocity: [f32; 2],
    stick: [f32; 2],
    last: Option<Instant>,
    last_motion: Option<Instant>,
    centered: bool,
    /// The cursor's motion the stick look took this poll (not the native look).
    delta: [i32; 2],
    /// Where the puzzle drag has put the left and right stick (raw, before
    /// the dead zone is cleared).
    drag: [Option<(f32, f32)>; 2],
    /// The mouse's stick while flying with `FlyMouse`.
    fly: Option<Box<Mouse>>,
}

/// The game's stick dead zone, cleared for the puzzle drag so a short drag
/// already has its direction (larp 1.2.0).
const DRAG_DEAD_ZONE: f32 = 0.24;
/// Drags shorter than this (stick units) stay centred.
const DRAG_REST: f32 = 0.02;

/// The stick's place after `dx`, `dy` mouse counts: `range` counts push it
/// fully, mouse up is stick up (unless `invert_y`), and it stays inside the
/// unit circle, so circling the mouse turns it round its rim.
fn drag_step(pos: (f32, f32), dx: f32, dy: f32, range: f32, invert_y: bool) -> (f32, f32) {
    let y_sign = if invert_y { 1.0 } else { -1.0 };
    let (x, y) = (pos.0 + dx / range, pos.1 + dy * y_sign / range);
    let len = x.hypot(y);
    if len > 1.0 { (x / len, y / len) } else { (x, y) }
}

/// The stick a drag's place gives the game: centred while short, else its
/// direction kept and its length lifted past the dead zone.
fn drag_output(pos: (f32, f32)) -> (f32, f32) {
    let len = pos.0.hypot(pos.1);
    if len < DRAG_REST {
        return (0.0, 0.0);
    }
    let out = DRAG_DEAD_ZONE + (1.0 - DRAG_DEAD_ZONE) * len.min(1.0);
    (pos.0 / len * out, pos.1 / len * out)
}

/// One stick's drag: held, it starts at the centre and follows the mouse;
/// let go, it is gone (the stick recentres).
fn advance_drag(slot: &mut Option<(f32, f32)>, held: bool, d: [i32; 2], range: f32, invert_y: bool) -> Option<(f32, f32)> {
    if !held {
        *slot = None;
        return None;
    }
    let pos = drag_step(slot.unwrap_or((0.0, 0.0)), d[0] as f32, d[1] as f32, range, invert_y);
    *slot = Some(pos);
    Some(drag_output(pos))
}

/// Of a key's axis and the mouse's, the one pushed further.
fn stronger(key: f32, mouse: f32) -> f32 {
    if mouse.abs() > key.abs() { mouse } else { key }
}

fn mouse() -> MutexGuard<'static, Mouse> {
    static STATE: OnceLock<Mutex<Mouse>> = OnceLock::new();
    STATE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// The cursor's displacement from the client area's centre, and the cursor
/// put back there; `None` without the focus, or with the cursor outside
/// the client area before the look has it.
fn recenter(hwnd: HWND, centered: bool) -> Option<[i32; 2]> {
    let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mut cursor = POINT { x: 0, y: 0 };
    // SAFETY: plain Win32 queries on a window of this process.
    unsafe {
        if wm::GetClientRect(hwnd, &mut rect) == 0 || rect.right <= 0 || rect.bottom <= 0 {
            return None;
        }
        let mut top_left = POINT { x: 0, y: 0 };
        let mut bottom_right = POINT { x: rect.right, y: rect.bottom };
        if windows_sys::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut top_left) == 0
            || windows_sys::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut bottom_right) == 0
            || wm::GetCursorPos(&mut cursor) == 0
            || wm::GetForegroundWindow() != hwnd
        {
            return None;
        }
        // Not pulled from the title bar or outside before the look has it.
        if !centered
            && (cursor.x < top_left.x || cursor.x >= bottom_right.x || cursor.y < top_left.y || cursor.y >= bottom_right.y)
        {
            return None;
        }
        let center = POINT {
            x: top_left.x + (bottom_right.x - top_left.x) / 2,
            y: top_left.y + (bottom_right.y - top_left.y) / 2,
        };
        let delta = [cursor.x - center.x, cursor.y - center.y];
        if delta != [0, 0] && wm::SetCursorPos(center.x, center.y) == 0 {
            return None;
        }
        Some(delta)
    }
}

impl Mouse {
    fn update_look(&mut self, delta: [i32; 2], now: Instant, elapsed: Duration, sensitivity: f32) {
        if delta != [0, 0] {
            self.last_motion = Some(now);
        }
        if self.last_motion.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(40)) {
            self.velocity = [0.0; 2];
            self.stick = [0.0; 2];
            return;
        }
        let seconds = elapsed.as_secs_f32().max(0.001);
        let weight = 1.0 - (-seconds / 0.020).exp();
        // Velocity filtered before it is limited: clamping bursts first
        // loses motion at low frame rates.
        for (v, d) in self.velocity.iter_mut().zip([delta[0] as f32, -(delta[1] as f32)]) {
            let target = d * sensitivity * 0.008 / seconds;
            *v += weight * (target - *v);
        }
        let length = self.velocity[0].hypot(self.velocity[1]);
        if length <= 0.001 {
            self.stick = [0.0; 2];
        } else {
            // Small movements past the controller's dead zone, direction kept.
            let gain = (0.24 + 0.76 * length.min(1.0)) / length;
            self.stick = self.velocity.map(|v| v * gain);
        }
    }
}

/// The pad mouse and keyboard make now, `keys` the keyboard's held keys as
/// the poll has them; `None` while off.
pub(super) fn sample(keys: &[KeyState]) -> Option<PadState> {
    let b = config()?;
    let mut m = mouse();
    // SAFETY: plain Win32 queries.
    let hwnd = unsafe { wm::GetForegroundWindow() };
    let mut pid = 0;
    unsafe { wm::GetWindowThreadProcessId(hwnd, &mut pid) };
    if MENU_OPEN.load(Relaxed) || hwnd.is_null() || pid != std::process::id() {
        crate::mouselook::set_captured(hwnd, false);
        crate::mouselook::divert(false);
        crate::mouselook::set_aim_scale(1.0);
        *m = Mouse::default();
        *wheel() = Wheel::default();
        return Some(PadState::default());
    }
    if m.window != hwnd as usize {
        *m = Mouse { window: hwnd as usize, ..Default::default() };
    }
    // The title's look takes the mouse 1:1 in the world; on its menus the
    // cursor is free, and on the weapon wheel the mouse is the stick.
    // With a pad used last the mouse lets the look go (`super::pad_last`): not captured, its
    // motion dropped, the cursor still hidden over the window, until a key or a button.
    let pad_last = super::pad_last();
    let native = crate::mouselook::installed() && crate::mouselook::menu_or_paused().is_none() && !mouse_locked() && !pad_last;
    crate::mouselook::set_captured(hwnd, native);
    let native = native && !crate::mouselook::radial_wheel_active();
    let now = Instant::now();
    let elapsed = m.last.map_or(Duration::from_millis(8), |last| now.duration_since(last));
    if native {
        m.velocity = [0.0; 2];
        m.stick = [0.0; 2];
        m.centered = false;
        m.delta = [0, 0];
        m.last = Some(now);
    } else if mouse_locked() || pad_last {
        // Locked out, or a pad in the user's hands: no stick from the mouse, the cursor left alone.
        *m = Mouse { window: hwnd as usize, ..Default::default() };
    } else if crate::mouselook::installed() && !crate::mouselook::captured() {
        // A menu: the cursor is the title's and the player's, not the look's.
        *m = Mouse { window: hwnd as usize, ..Default::default() };
    } else if elapsed >= Duration::from_millis(8) {
        let displacement = recenter(hwnd, m.centered);
        let delta = if m.centered { displacement.unwrap_or_default() } else { [0, 0] };
        m.centered = displacement.is_some();
        m.update_look(delta, now, elapsed, b.sensitivity);
        m.delta = delta;
        m.last = Some(now);
    } else {
        m.delta = [0, 0];
    }
    // The mouse buttons held now, a bit per virtual key.
    // SAFETY: plain Win32 queries.
    let physical = [1u8, 2, 4, 5, 6]
        .into_iter()
        .filter(|_| !mouse_locked())
        .filter(|vk| unsafe { GetAsyncKeyState((*vk).into()) } < 0)
        .fold(0u32, |v, vk| v | 1 << vk);
    // On the title's menus and map the mouse is theirs (`menumouse`): its
    // buttons and wheel are not the bindings'. Back in the world, a button
    // still held from a menu's click does nothing until let go.
    let ui = crate::mouselook::ui_mode();
    let was_ui = UI_WAS_ON.swap(ui != UiMode::None, Relaxed);
    if ui != UiMode::None && !was_ui {
        forget_buttons();
        *wheel() = Wheel::default();
        crate::native_actions::clear_wheel();
    } else if ui == UiMode::None && was_ui {
        SWALLOWED.store(physical, Relaxed);
        forget_buttons();
    }
    let swallowed = SWALLOWED.fetch_and(physical, Relaxed) & physical;
    let ui_pad = super::menumouse::pad(ui, physical);
    static START: OnceLock<Instant> = OnceLock::new();
    let ms = now.duration_since(*START.get_or_init(|| now)).as_millis() as u64;
    let wheel_key = wheel().poll(ms);
    let held = |vk: u8| match vk {
        _ if ui != UiMode::None && (is_mouse_button(vk) || vk == WHEEL_UP || vk == WHEEL_DOWN) => false,
        WHEEL_UP | WHEEL_DOWN => wheel_key == Some(vk),
        _ if is_mouse_button(vk) => swallowed & (1 << vk) == 0 && (latched(vk) || physical & (1 << vk) != 0),
        _ => key_held(keys, vk),
    };
    // Where the player sits, read only when a setting needs it.
    let in_world = ui == UiMode::None;
    let seat = if in_world && b.wants_seat() { crate::vehicle::seat() } else { Seat::None };
    // Flying (the pilot's seat) or driving (a driver's seat, or Caps Lock on),
    // off the menus: the layer's keys do only what it binds. Flying wins.
    let flying = in_world && b.flying(seat);
    let driving = in_world && !flying && b.driving(seat);
    let layer = if flying {
        Some(&b.fly)
    } else if driving {
        Some(&b.drive)
    } else {
        None
    };
    // The drag keys only drag.
    let on_foot = |vk: u8| !layer.is_some_and(|l| l.has(vk)) && !b.drags(vk) && held(vk);
    let mut axes = b.axes.each_ref().map(|keys| u8::from(keys.iter().copied().any(on_foot)) as f32);
    let mut layer_buttons = 0;
    if let Some(l) = layer {
        for (axis, keys) in axes.iter_mut().zip(&l.axes) {
            if keys.iter().copied().any(held) {
                *axis = 1.0;
            }
        }
        layer_buttons = l.buttons.iter().filter(|(vk, _)| held(*vk)).fold(0, |v, (_, bit)| v | bit);
    }
    let moving = axes[2..6].iter().any(|a| *a != 0.0);
    let sprint_wanted = in_world && layer.is_none() && moving && b.sprint.iter().copied().any(held);
    let sprint_buttons = lock_sprint().step(sprint_wanted, now, b.sprint_mode);
    // Walking: the movement keys push the stick part of the way.
    let walk = if layer.is_none() && b.walk.iter().copied().any(held) { b.walk_scale } else { 1.0 };
    let mut buttons = b.buttons.iter().filter(|(vk, _)| on_foot(*vk)).fold(ui_pad.buttons, |v, (_, bit)| v | bit)
        | sprint_buttons
        | layer_buttons;
    let left_trigger = axes[0].max(ui_pad.left_trigger);
    let mut left = [(axes[3] - axes[2]) * walk, (axes[5] - axes[4]) * walk];
    // The look keys over the mouse while one is held.
    let mut right = [
        if axes[7] - axes[6] != 0.0 { axes[7] - axes[6] } else { m.stick[0] },
        if axes[9] - axes[8] != 0.0 { axes[9] - axes[8] } else { m.stick[1] },
    ];

    // The mouse on a stick instead of the look: a puzzle drag key held, or
    // flying with `FlyMouse` (the native look's counts are diverted here).
    let mouse_free = in_world && !mouse_locked() && !crate::mouselook::radial_wheel_active() && (native || m.centered);
    let drag_held = [&b.left_drag, &b.right_drag].map(|keys| mouse_free && keys.iter().copied().any(held));
    let fly_mouse = flying && b.fly_mouse && mouse_free;
    let diverted = drag_held[0] || drag_held[1] || fly_mouse;
    crate::mouselook::divert(diverted && native);
    if diverted {
        let delta = if native {
            let (dx, dy) = crate::mouselook::take_raw();
            [dx, dy]
        } else {
            m.delta
        };
        let range = b.drag_range;
        let invert_y = b.aim.invert_y;
        let [l, r] = &mut m.drag;
        let left_drag = advance_drag(l, drag_held[0], delta, range, invert_y);
        let right_drag = advance_drag(r, drag_held[1], delta, range, invert_y);
        if let Some(d) = right_drag {
            right = [d.0, d.1];
        } else {
            right = [0.0; 2];
        }
        if let Some(d) = left_drag {
            left = [d.0, d.1];
        } else if fly_mouse {
            // Pitch and roll from the mouse, as the stick look makes it (its
            // own filter: the native look's is cleared every poll).
            let sensitivity = b.sensitivity;
            let fly = m.fly.get_or_insert_with(Default::default);
            fly.update_look(delta, now, elapsed, sensitivity);
            let y = if b.aim.invert_y { -fly.stick[1] } else { fly.stick[1] };
            left = [stronger(left[0], fly.stick[0]), stronger(left[1], y)];
        }
    } else {
        m.drag = [None, None];
    }
    if !fly_mouse {
        m.fly = None;
    }

    // On foot with a weapon setting: the weapon in hand, read only then.
    let aiming_free = seat == Seat::None && layer.is_none() && in_world && !crate::mouselook::radial_wheel_active();
    let unarmed = if aiming_free && b.wants_weapon() { crate::vehicle::is_unarmed() } else { None };
    // `LmbMelee`: unarmed, the left button also presses X; an unknown weapon
    // does nothing, so a gun never melees.
    if b.lmb_melee && unarmed == Some(true) && held(1) {
        buttons |= X;
    }
    if b.ads != 1.0 {
        crate::mouselook::set_aim_scale(if unarmed == Some(false) && left_trigger > 0.5 { b.ads } else { 1.0 });
    }
    Some(PadState {
        buttons,
        left_trigger,
        right_trigger: axes[1].max(ui_pad.right_trigger),
        left_x: left[0],
        left_y: left[1],
        right_x: right[0],
        right_y: right[1],
    })
}


/// Whether `vk` is held in `keys`. The poll reports Shift, Ctrl and Alt by
/// side only (`0xA0`..=`0xA5`, as devices do), so their generic keys
/// (`0x10`..=`0x12`, the names Shift, Ctrl and Alt) are either side's.
fn key_held(keys: &[KeyState], vk: u8) -> bool {
    let sides = match vk {
        0x10 => [0xA0, 0xA1],
        0x11 => [0xA2, 0xA3],
        0x12 => [0xA4, 0xA5],
        _ => [vk, vk],
    };
    keys.iter().any(|k| sides.contains(&k.virtual_key))
}

/// A sprint click starts this long after the player starts moving (the
/// stick already pushed when the game sees it in), and holds this long.
const SPRINT_DELAY: Duration = Duration::from_millis(60);
const SPRINT_CLICK: Duration = Duration::from_millis(120);
/// `tap`: A pressed this long, then let go this long, over and over.
const SPRINT_TAP_ON: Duration = Duration::from_millis(70);
const SPRINT_TAP_OFF: Duration = Duration::from_millis(90);

/// How the pad sprints (`SprintMode` in bindings.ini).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SprintMode {
    /// The left stick clicked once as the player starts moving.
    #[default]
    Click,
    /// The left stick held in while moving.
    HoldLs,
    /// A tapped over and over while moving (GTA V's way).
    TapA,
    /// A held while moving.
    HoldA,
}

impl SprintMode {
    fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "click" => Self::Click,
            "hold" | "holdls" => Self::HoldLs,
            "tap" | "tapa" => Self::TapA,
            "holda" => Self::HoldA,
            _ => return None,
        })
    }
}

/// Sprint as the pad does it, while the player moves with a sprint key held
/// (never standing still, where the stick's click is another action).
#[derive(Default)]
struct Sprint {
    /// Since when sprint has been wanted.
    since: Option<Instant>,
}

impl Sprint {
    /// The pad buttons sprint presses now.
    fn step(&mut self, wanted: bool, now: Instant, mode: SprintMode) -> u32 {
        if !wanted {
            self.since = None;
            return 0;
        }
        let since = *self.since.get_or_insert(now);
        let t = now.duration_since(since);
        match mode {
            SprintMode::Click => {
                if t >= SPRINT_DELAY && t < SPRINT_DELAY + SPRINT_CLICK {
                    LEFT_STICK
                } else {
                    0
                }
            }
            SprintMode::HoldLs => LEFT_STICK,
            SprintMode::HoldA => A,
            SprintMode::TapA => {
                let period = (SPRINT_TAP_ON + SPRINT_TAP_OFF).as_micros();
                if t.as_micros() % period < SPRINT_TAP_ON.as_micros() { A } else { 0 }
            }
        }
    }
}

fn lock_sprint() -> MutexGuard<'static, Sprint> {
    static SPRINT: OnceLock<Mutex<Sprint>> = OnceLock::new();
    SPRINT.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// The mouse was the menus' at the last poll.
static UI_WAS_ON: AtomicBool = AtomicBool::new(false);
/// Mouse buttons held since a menu let the mouse go: ignored until let go.
static SWALLOWED: AtomicU32 = AtomicU32::new(0);

/// The windows' message handler (`larp_gpu::on_window_input`): mouse
/// buttons and the wheel noted, the buttons forgotten with the focus, and
/// the cursor hidden over the client area while the look holds it. Every
/// message but a hidden cursor's goes on to the window as before.
pub(crate) fn window_message(hwnd: *mut std::ffi::c_void, message: u32, wparam: usize, lparam: isize) -> Option<isize> {
    // F10 open: the arrow, whatever else would hide it.
    if MENU_OPEN.load(Relaxed) && message == wm::WM_SETCURSOR && (lparam & 0xFFFF) as u32 == wm::HTCLIENT {
        // SAFETY: plain Win32 calls on the window's thread; a system cursor.
        unsafe { wm::SetCursor(wm::LoadCursorW(std::ptr::null_mut(), wm::IDC_ARROW)) };
        return Some(1);
    }
    // A pad in use and the window fullscreen: no cursor (`padcursor`).
    if let Some(answer) = super::padcursor::window_message(hwnd, message, lparam) {
        return Some(answer);
    }
    // Without bindings.ini: the keyboard and mouse of `LARP_CONTROLS` (`mouse`).
    if !enabled() {
        return super::mouse::handle_window_message(hwnd, message, wparam, lparam).then_some(0);
    }
    note_drive_toggle(message);
    // The lock's key, pressed (not repeated).
    if message == wm::WM_KEYDOWN
        && (lparam >> 30) & 1 == 0
        && config().and_then(|b| b.mouse_lock).is_some_and(|k| usize::from(k) == wparam)
    {
        let locked = !MOUSE_LOCKED.fetch_xor(true, Relaxed);
        forget_buttons();
        *wheel() = Wheel::default();
        crate::native_actions::clear_wheel();
        if locked {
            crate::mouselook::set_captured(hwnd, false);
        }
        tracing::info!(locked, "mouse and keyboard: the mouse is {}", if locked { "locked out of the game" } else { "the game's again" });
        return None;
    }
    crate::mouselook::window_message(hwnd, message, lparam);
    if mouse_locked() {
        // The cursor is the desktop's; keys still play.
        if message == wm::WM_KILLFOCUS {
            forget_buttons();
        }
        return None;
    }
    // The title's menus and map: the cursor shows and is theirs.
    let ui = crate::mouselook::ui_mode();
    if ui != UiMode::None {
        match message {
            wm::WM_SETCURSOR if (lparam & 0xFFFF) as u32 == wm::HTCLIENT => {
                // SAFETY: plain Win32 calls on the window's thread; a system cursor.
                unsafe { wm::SetCursor(wm::LoadCursorW(std::ptr::null_mut(), wm::IDC_ARROW)) };
                return Some(1);
            }
            wm::WM_KILLFOCUS => forget_buttons(),
            _ => {
                super::menumouse::window_message(ui, hwnd, message, wparam, lparam);
            }
        }
        return None;
    }
    match message {
        wm::WM_MOUSEWHEEL => wheel_scroll(hwnd, i32::from((wparam >> 16) as u16 as i16)),
        wm::WM_KILLFOCUS => forget_buttons(),
        wm::WM_SETCURSOR if (lparam & 0xFFFF) as u32 == wm::HTCLIENT && hides_cursor() => {
            // SAFETY: a plain Win32 call on the window's thread.
            unsafe { wm::SetCursor(std::ptr::null_mut()) };
            return Some(1);
        }
        _ => {
            note_button(message, wparam);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_setting_reads_keys_pad_and_auto() {
        assert_eq!(parse("A = Enter").unwrap().prompts, PromptMode::Keys);
        assert_eq!(parse("Prompts = pad").unwrap().prompts, PromptMode::Pad);
        assert_eq!(parse("Prompts = Auto").unwrap().prompts, PromptMode::Auto);
        assert!(parse("Prompts = sometimes").is_err());
    }

    #[test]
    fn focus_presses_both_sticks_and_is_no_sticks_key_cap() {
        use crate::prompts::pad::PadControl as C;
        let b = parse("LS = Ctrl\nRS = C\nFocus = Z").unwrap();
        let z = key("Z").unwrap();
        assert!(b.buttons.contains(&(z, LEFT_STICK | RIGHT_STICK)));
        let caps = prompt_keys_of(&b);
        let of = |c: C| caps.iter().find(|(control, _)| *control == c).map(|(_, keys)| keys.clone());
        assert_eq!(of(C::LeftStick), Some(vec![key("Ctrl").unwrap()]));
        assert_eq!(of(C::RightStick), Some(vec![key("C").unwrap()]));
    }

    #[test]
    fn launcher_prompt_choice_reads_its_four_values() {
        use crate::prompts::{Choice, parse_choice};
        assert_eq!(parse_choice(None), Choice::Auto);
        assert_eq!(parse_choice(Some("auto")), Choice::Auto);
        assert_eq!(parse_choice(Some("Xbox")), Choice::Xbox);
        assert_eq!(parse_choice(Some("playstation")), Choice::PlayStation);
        assert_eq!(parse_choice(Some(" keys ")), Choice::Keys);
    }

    #[test]
    fn drive_auto_is_on_unless_turned_off() {
        assert!(parse("A = Enter").unwrap().drive_auto);
        assert!(!parse("DriveAuto = 0").unwrap().drive_auto);
        assert!(parse("DriveAuto = 1").unwrap().drive_auto);
        assert!(parse("DriveAuto = maybe").is_err());
        // On foot (no game here), with the toggle off: the layer stays off.
        let b = parse("Drive.RT = W\nDriveAuto = 1").unwrap();
        assert!(!b.driving(Seat::None));
        assert!(b.driving(Seat::Driver));
        assert!(!b.driving(Seat::AircraftPilot));
        // Caps Lock on: on foot still nothing (W stays forward), as a passenger the driving keys
        DRIVE_TOGGLED.store(true, Relaxed);
        assert!(!b.driving(Seat::None));
        assert!(b.driving(Seat::Passenger));
        DRIVE_TOGGLED.store(false, Relaxed);
    }

    #[test]
    fn fly_layer_reads_and_wants_the_pilots_seat() {
        let b = parse("Fly.RT = Shift, NumAdd\nFly.X = Q\nFly.MoveUp = Num8").unwrap();
        assert!(b.fly_auto && !b.fly_mouse);
        assert_eq!(b.fly.axes[1], vec![0x10, 0x6B]);
        assert_eq!(b.fly.buttons, vec![(b'Q', X)]);
        assert_eq!(b.fly.axes[5], vec![0x68]);
        assert!(b.flying(Seat::AircraftPilot) && !b.flying(Seat::Driver) && !b.flying(Seat::None));
        assert!(!parse("Fly.RT = Shift\nFlyAuto = 0").unwrap().flying(Seat::AircraftPilot));
        assert!(parse("FlyMouse = 1").unwrap().fly_mouse);
        assert!(!parse("A = Enter").unwrap().flying(Seat::AircraftPilot), "unbound: never on");
        assert!(parse("Fly.Nope = Q").is_err());
        assert_eq!(key("NumSubtract"), Some(0x6D));
        assert_eq!(key("Num0"), Some(0x60));
    }

    #[test]
    fn drag_melee_and_ads_read() {
        let b = parse("LeftStickDrag = Mouse4\nRightStickDrag = Mouse5\nDragRange = 250\nLmbMelee = 1\nAdsSensitivity = 0.5").unwrap();
        assert_eq!(b.left_drag, vec![5]);
        assert_eq!(b.right_drag, vec![6]);
        assert!(b.drags(5) && b.drags(6) && !b.drags(4));
        assert!((b.drag_range - 250.0).abs() < 1e-6);
        assert!(b.lmb_melee && b.wants_weapon() && b.wants_seat());
        assert!((b.ads - 0.5).abs() < 1e-6);
        let d = parse("A = Enter").unwrap();
        assert!(!d.lmb_melee && d.ads == 1.0 && !d.wants_weapon() && d.drag_range == 400.0);
        assert!(parse("LeftStickDrag =").unwrap().left_drag.is_empty());
        assert!(parse("AdsSensitivity = 5").is_err());
        assert!(parse("DragRange = 0").is_err());
    }

    #[test]
    fn drag_follows_the_mouse_and_lets_go() {
        let mut slot = None;
        // 400 counts right: a full stick right.
        let out = advance_drag(&mut slot, true, [400, 0], 400.0, false).unwrap();
        assert!((out.0 - 1.0).abs() < 1e-6 && out.1 == 0.0);
        // Mouse up is stick up; the place stays inside the circle.
        let out = advance_drag(&mut slot, true, [0, -400], 400.0, false).unwrap();
        assert!(out.1 > 0.0 && (out.0.hypot(out.1) - 1.0).abs() < 1e-5);
        // A short drag still clears the dead zone, direction kept.
        let mut short = None;
        let o = advance_drag(&mut short, true, [10, 0], 400.0, false).unwrap();
        assert!(o.0 > DRAG_DEAD_ZONE && o.1 == 0.0);
        assert_eq!(advance_drag(&mut slot, false, [5, 5], 400.0, false), None);
        assert_eq!(slot, None);
        assert_eq!(drag_output((0.001, 0.0)), (0.0, 0.0));
        let inv = advance_drag(&mut None, true, [0, -100], 400.0, true).unwrap();
        assert!(inv.1 < 0.0);
    }

    #[test]
    fn drive_layer_and_walk_read() {
        let b = parse("MoveUp = W\nDrive.RT = W\nDrive.RB = Space\nDriveToggle = CapsLock\nWalk = G\nWalkScale = 0.4").unwrap();
        assert_eq!(b.drive_toggle, Some(0x14));
        assert_eq!(b.drive.axes[1], vec![b'W']);
        assert_eq!(b.drive.buttons, vec![(b' ', RIGHT_SHOULDER)]);
        assert!(b.drive.has(b'W') && !b.drive.has(b'A'));
        assert_eq!(b.walk, vec![b'G']);
        assert!((b.walk_scale - 0.4).abs() < 1e-6);
        assert!(parse("Drive.Nope = W").is_err());
        assert!(parse("WalkScale = 3").is_err());
    }

    #[test]
    fn mouse_lock_key_reads_function_keys_and_none() {
        assert_eq!(parse("A = Enter").unwrap().mouse_lock, Some(0x77));
        assert_eq!(parse("MouseLock = F7").unwrap().mouse_lock, Some(0x76));
        assert_eq!(parse("MouseLock = none").unwrap().mouse_lock, None);
        assert_eq!(key("F12"), Some(0x7B));
        assert_eq!(key("F"), Some(b'F'));
        assert!(parse("MouseLock = F25").is_err());
    }

    #[test]
    fn continuous_motion_and_release() {
        let mut m = Mouse::default();
        let start = Instant::now();
        let dt = Duration::from_millis(8);
        m.update_look([1, 0], start, dt, 0.135);
        assert!(m.stick[0] > 0.24);
        for i in 1..12 {
            m.update_look([20, -20], start + dt * i, dt, 0.135);
        }
        assert!((m.stick[0] - m.stick[1]).abs() < 0.001);
        assert!((m.stick[0].hypot(m.stick[1]) - 1.0).abs() < 0.001);
        m.update_look([0, 0], start + dt * 12, dt, 0.135);
        assert!(m.stick[0] > 0.0);
        m.update_look([0, 0], start + dt * 17, dt, 0.135);
        assert_eq!(m.stick, [0.0; 2]);
    }

    #[test]
    fn shipped_profile_maps_triggers_and_vehicle() {
        let b = parse(include_str!("bindings.ini")).unwrap();
        assert_eq!(b.axes[1], [1]);
        assert_eq!(b.axes[0], [2]);
        assert!(b.buttons.contains(&(b'F', Y)));
        assert!(parse("RT=NotAKey").is_err());
    }

    #[test]
    fn generic_modifiers_match_either_side() {
        let held = |vk: u8| vec![KeyState { virtual_key: vk, ..Default::default() }];
        assert!(key_held(&held(0xA0), 0x10));
        assert!(key_held(&held(0xA1), 0x10));
        assert!(key_held(&held(0xA3), 0x11));
        assert!(!key_held(&held(0xA0), 0x11));
        assert!(key_held(&held(b'W'), b'W'));
    }

    #[test]
    fn sprint_modes() {
        let ms = Duration::from_millis;
        let mut s = Sprint::default();
        let t = Instant::now();
        let click = SprintMode::Click;
        assert_eq!(s.step(false, t, click), 0);
        assert_eq!(s.step(true, t, click), 0);
        assert_eq!(s.step(true, t + ms(60), click), LEFT_STICK);
        assert_eq!(s.step(true, t + ms(179), click), LEFT_STICK);
        assert_eq!(s.step(true, t + ms(180), click), 0);
        assert_eq!(s.step(true, t + ms(3000), click), 0);
        assert_eq!(s.step(false, t + ms(4000), click), 0);
        assert_eq!(s.step(true, t + ms(5000), click), 0);
        assert_eq!(s.step(true, t + ms(5060), click), LEFT_STICK);
        let mut s = Sprint::default();
        assert_eq!(s.step(true, t, SprintMode::TapA), A);
        assert_eq!(s.step(true, t + ms(100), SprintMode::TapA), 0);
        assert_eq!(s.step(true, t + ms(170), SprintMode::TapA), A);
        assert_eq!(s.step(true, t, SprintMode::HoldLs), LEFT_STICK);
        let b = parse("Sprint = Shift\nSprintMode = tap\nA = Enter").unwrap();
        assert_eq!(b.sprint, [16]);
        assert_eq!(b.sprint_mode, SprintMode::TapA);
        assert_eq!(b.buttons, [(13, A)]);
        assert!(parse("SprintMode = fast").is_err());
    }

    #[test]
    fn wheel_notch_is_one_pulse_then_gap() {
        let mut w = Wheel::default();
        w.scroll(120);
        assert_eq!(w.poll(1000), Some(WHEEL_UP));
        assert_eq!(w.poll(1069), Some(WHEEL_UP));
        assert_eq!(w.poll(1070), None);
        w.scroll(-240);
        assert_eq!(w.poll(1080), None);
        assert_eq!(w.poll(1110), Some(WHEEL_DOWN));
        assert_eq!(w.poll(1180), None);
        assert_eq!(w.poll(1220), Some(WHEEL_DOWN));
    }

    #[test]
    fn wheel_fractions_add_up_and_reversal_drops_them() {
        let mut w = Wheel::default();
        w.scroll(60);
        assert_eq!(w.poll(0), None);
        w.scroll(60);
        assert_eq!(w.poll(0), Some(WHEEL_UP));
        let mut w = Wheel::default();
        w.scroll(100);
        w.scroll(-100);
        assert_eq!(w.poll(0), None);
    }
}

/// The keys bindings.ini binds to each pad control, first choice first, for
/// the prompts' key caps (`prompts::use_bound_keys`); `None` while mouse and
/// keyboard is off. The sprint keys come first on the left stick: it is what
/// a sprint prompt pictures.
pub(crate) fn prompt_keys() -> Option<Vec<(crate::prompts::pad::PadControl, Vec<u8>)>> {
    config().map(prompt_keys_of)
}

/// [`prompt_keys`] of the bindings `b`.
fn prompt_keys_of(b: &Bindings) -> Vec<(crate::prompts::pad::PadControl, Vec<u8>)> {
    use crate::prompts::pad::PadControl as C;
    let by_bit = [
        (A, C::A),
        (B, C::B),
        (X, C::X),
        (Y, C::Y),
        (LEFT_SHOULDER, C::LeftShoulder),
        (RIGHT_SHOULDER, C::RightShoulder),
        (LEFT_STICK, C::LeftStick),
        (RIGHT_STICK, C::RightStick),
        (MENU, C::Menu),
        (VIEW, C::View),
        (UP, C::Up),
        (DOWN, C::Down),
        (LEFT, C::Left),
        (RIGHT, C::Right),
    ];
    let axes = [
        C::LeftTrigger,
        C::RightTrigger,
        C::LeftStickLeft,
        C::LeftStickRight,
        C::LeftStickDown,
        C::LeftStickUp,
        C::RightStickLeft,
        C::RightStickRight,
        C::RightStickDown,
        C::RightStickUp,
    ];
    let mut keys = Vec::new();
    if !b.sprint.is_empty() {
        keys.push((C::LeftStick, b.sprint.clone()));
    }
    for (bit, control) in by_bit {
        // A key that presses several buttons at once (`Focus`) is not one button's key cap.
        let bound: Vec<u8> = b.buttons.iter().filter(|(_, bits)| *bits == bit).map(|&(vk, _)| vk).collect();
        if !bound.is_empty() {
            keys.push((control, bound));
        }
    }
    for (bound, control) in b.axes.iter().zip(axes) {
        if !bound.is_empty() {
            keys.push((control, bound.clone()));
        }
    }
    keys
}

/// What the title's button prompts show while mouse and keyboard is on
/// (`Prompts` in bindings.ini). The title keeps the first icon movie it
/// loads for the whole session (later loads of it change nothing on
/// screen), so the choice is made once, at its first load, about 8 s into
/// a run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PromptMode {
    /// Key caps of the keys bindings.ini binds.
    #[default]
    Keys,
    /// The title's own Xbox buttons.
    Pad,
    /// Key caps unless a pad's button was pressed last when the icon
    /// movie first loads.
    Auto,
    /// The title's Xbox buttons with the bound key's cap beside each
    /// (swizz), for playing with both.
    Both,
}

impl PromptMode {
    fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "keys" | "keyboard" | "on" | "1" => Some(Self::Keys),
            "pad" | "controller" | "xbox" | "off" | "0" => Some(Self::Pad),
            "auto" => Some(Self::Auto),
            "both" => Some(Self::Both),
            _ => None,
        }
    }
}

/// What the prompts show; `None` while mouse and keyboard is off.
pub(crate) fn prompt_mode() -> Option<PromptMode> {
    config().map(|b| b.prompts)
}
