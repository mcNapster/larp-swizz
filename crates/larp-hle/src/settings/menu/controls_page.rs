//! The Controls page of the F10 menu: what each key does, changed in the
//! game. Each row is a control of bindings.ini (`gameinput::mnk`) with the
//! keys the file binds to it; A/Enter waits for the next key or mouse button
//! and binds it in place of them, Insert adds it beside them, Delete unbinds
//! the row. The file is written and read again at once (`mnk::reload`), so
//! a change plays at once; a line larp would not read is refused, and the
//! file stays as it was.

use larp_gpu::overlay::{self, Band, Panel, Tone};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use super::super::State;
use super::{
    ABOUT_ROWS, BACK, COLUMNS, CONFIRM, CONTROLS, DOWN, EFFECT_ROWS, LABEL_AT, LEFT, NEXT_PAGE, PAGE_COUNT, PREV_PAGE,
    RIGHT, UP, VALUE_AT, VISIBLE, WHEN_AT, close, row, rule, span, title_row, wrap,
};
use crate::modules::gameinput::mnk;

/// bindings.ini's name, the label shown, and what it does (the game's
/// Classic controls; another controller preset in the game's own settings
/// moves the pad buttons' actions).
pub(super) const ROWS: &[(&str, &str, &str)] = &[
    ("MoveUp", "Move forward", "The left stick up: walk and run forward."),
    ("MoveDown", "Move back", "The left stick down."),
    ("MoveLeft", "Move / steer left", "The left stick left: strafe on foot, steer in a vehicle."),
    ("MoveRight", "Move / steer right", "The left stick right."),
    ("Sprint", "Sprint", "Held while moving, sprints as SprintMode says in bindings.ini (click, hold, tap or holda)."),
    ("Walk", "Walk slowly", "Held, the movement keys push the stick only part of the way (WalkScale)."),
    ("RT", "Shoot (RT)", "The right trigger: shoot on foot, throttle in aircraft."),
    ("LT", "Aim (LT)", "The left trigger: aim on foot."),
    ("A", "Pad A", "Classic preset: sprint, and confirm in menus."),
    ("B", "Pad B", "Classic preset: reload, and back in menus."),
    ("X", "Pad X", "Classic preset: jump, climb, melee."),
    ("Y", "Pad Y", "Classic preset: enter and leave vehicles."),
    ("LB", "Pad LB", "Classic preset: the weapon wheel."),
    ("RB", "Pad RB", "Classic preset: take cover; fire from a vehicle."),
    ("LS", "Pad LS (left stick in)", "Classic preset: crouch on foot, horn in a vehicle."),
    ("RS", "Pad RS (right stick in)", "Classic preset: look behind."),
    ("Focus", "Focus (LS + RS)", "Both sticks pressed in at once from one key."),
    ("Menu", "Pause menu", "The pad's Menu button."),
    ("View", "Camera / map (View)", "The pad's View button: camera distance, the map."),
    ("DpadUp", "D-pad up", "The phone."),
    ("DpadDown", "D-pad down", "D-pad down."),
    ("DpadLeft", "D-pad left", "D-pad left."),
    ("DpadRight", "D-pad right", "D-pad right: interact."),
    ("LookUp", "Look up (keys)", "Pushes the right stick from a key (lockpicks, hotwiring); the mouse still looks."),
    ("LookDown", "Look down (keys)", "The right stick down from a key."),
    ("LookLeft", "Look left (keys)", "The right stick left from a key."),
    ("LookRight", "Look right (keys)", "The right stick right from a key."),
    ("Drive.RT", "Driving: gas", "While driving (the driving keys are on in a driver's seat with DriveAuto): the throttle."),
    ("Drive.LT", "Driving: brake / reverse", "While driving: brake and reverse."),
    ("Drive.RB", "Driving: handbrake", "While driving: the handbrake."),
    ("Drive.LS", "Driving: horn / nitrous", "While driving: the left stick in (horn)."),
    ("DriveToggle", "Driving keys toggle", "Turns the driving keys on and off by hand (its light, as Caps Lock's, shows it). none: only by the seat."),
    ("Headlights", "Headlights (native)", "The game's own PC headlights control (Native PC Actions on, Swizz Player page)."),
    ("SwitchShoulder", "Switch shoulder (native)", "Swaps the camera's shoulder while aiming (Native PC Actions)."),
    ("Dive", "Dive underwater (native)", "Dives while swimming (Native PC Actions)."),
    ("QuickThrow", "Quick throw / detonate (native)", "Throws while aiming, detonates (Native PC Actions)."),
    ("VehicleAim", "Aim from a vehicle (native)", "Aims a drive-by without braking (Native PC Actions)."),
    ("LeftStickDrag", "Puzzle drag: left stick", "Held, the mouse places the left stick (slide and turn puzzles)."),
    ("RightStickDrag", "Puzzle drag: right stick", "Held, the mouse places the right stick."),
    ("MouseLock", "Mouse lock", "Locks the mouse out of the game and back (one key, F1 to F24)."),
];

/// The page's actions.
pub(super) fn act(s: &mut State, act: u32) {
    let at = s.menu.cursor[CONTROLS].min(ROWS.len() - 1);
    s.menu.note = None;
    if act & UP != 0 {
        s.menu.cursor[CONTROLS] = (at + ROWS.len() - 1) % ROWS.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[CONTROLS] = (at + 1) % ROWS.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (CONTROLS + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (CONTROLS + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        if !mnk::enabled() {
            s.menu.note = Some("Mouse and keyboard is off this run (no bindings.ini at the start): nothing to change.".into());
        } else {
            s.menu.capture = Some((at, false, false));
            mnk::MENU_WHEEL.store(0, std::sync::atomic::Ordering::Relaxed);
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }
    let at = s.menu.cursor[CONTROLS];
    let top = &mut s.menu.top[CONTROLS];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

fn down(vk: i32) -> bool {
    // SAFETY: a plain Win32 query.
    unsafe { GetAsyncKeyState(vk) < 0 }
}

/// The key pressed now, for a binding: mouse buttons, then keys; Shift,
/// Ctrl and Alt as either side's.
fn pressed_key() -> Option<u8> {
    let skip = |vk: i32| matches!(vk, 0x03 | 0x07 | 0x0A..=0x0C | 0x15..=0x1A | 0x1C..=0x1F | 0x5B..=0x5F | 0xA0..=0xA5 | 0xFF);
    (1..=0xFEi32).filter(|&vk| !skip(vk)).find(|&vk| down(vk)).map(|vk| vk as u8)
}

fn any_down() -> bool {
    (1..=0xFEi32).any(down)
}

/// A poll while the page waits for a key: true when the panel changed.
pub(super) fn capture_poll(s: &mut State) -> bool {
    let Some((row_at, add, armed)) = s.menu.capture else { return false };
    if !armed {
        if !any_down() {
            s.menu.capture = Some((row_at, add, true));
            mnk::MENU_WHEEL.store(0, std::sync::atomic::Ordering::Relaxed);
        }
        return false;
    }
    let wheel = mnk::MENU_WHEEL.swap(0, std::sync::atomic::Ordering::Relaxed);
    let key = match wheel {
        d if d > 0 => Some(mnk::WHEEL_UP_KEY),
        d if d < 0 => Some(mnk::WHEEL_DOWN_KEY),
        _ => pressed_key(),
    };
    let Some(vk) = key else { return false };
    s.menu.capture = None;
    // The key that ended it is not the title's (`swallow` until let go).
    s.menu.held = u32::MAX;
    let (name, label, _) = ROWS[row_at];
    s.menu.note = Some(match vk {
        0x1B | 0x79 => "Not changed.".into(),
        0x2E => match mnk::set_binding(name, "none") {
            Ok(()) => format!("{label}: unbound."),
            Err(e) => format!("{label} not changed: {e}"),
        },
        _ => {
            let key = mnk::key_name(vk);
            let value = match mnk::binding_text(name).filter(|_| add) {
                Some(old) if !old.is_empty() && !old.eq_ignore_ascii_case("none") => format!("{old}, {key}"),
                _ => key.clone(),
            };
            match mnk::set_binding(name, &value) {
                Ok(()) => format!("{label}: {value}. Saved to bindings.ini; plays now."),
                Err(e) => format!("{label} not changed: {e}"),
            }
        }
    });
    true
}

/// Adds the next key beside the row's (Insert), or unbinds it (Delete):
/// keys the menu does not otherwise use, read here.
pub(super) fn side_keys(s: &mut State) -> bool {
    if s.menu.capture.is_some() || !mnk::enabled() {
        return false;
    }
    let at = s.menu.cursor[CONTROLS].min(ROWS.len() - 1);
    if down(0x2D) {
        s.menu.capture = Some((at, true, false));
        return true;
    }
    if down(0x2E) {
        let (name, label, _) = ROWS[at];
        s.menu.note = Some(match mnk::set_binding(name, "none") {
            Ok(()) => format!("{label}: unbound."),
            Err(e) => format!("{label} not changed: {e}"),
        });
        while down(0x2E) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        return true;
    }
    false
}

pub(super) fn show(s: &State) {
    let at = s.menu.cursor[CONTROLS].min(ROWS.len() - 1);
    let top = s.menu.top[CONTROLS];
    let mut rows = vec![
        title_row(CONTROLS),
        row(
            Band::Plain,
            vec![
                span(1, "Your keys (bindings.ini): changes save and play at once.", Tone::Dim),
                span(WHEN_AT + 6, format!("{}/{}", at + 1, ROWS.len()), Tone::Dim),
            ],
        ),
        rule(),
    ];
    for slot in 0..VISIBLE {
        let Some(&(name, label, _)) = ROWS.get(top + slot) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let selected = top + slot == at;
        let mut spans = vec![span(LABEL_AT, label, if selected { Tone::Heading } else { Tone::Text })];
        match s.menu.capture.filter(|_| selected) {
            Some((_, add, _)) => {
                spans.push(span(VALUE_AT, if add { "[ press a key to add ]" } else { "[ press a key ]" }, Tone::Later));
            }
            None => {
                let keys = mnk::binding_text(name).unwrap_or_default();
                let shown = if keys.is_empty() || keys.eq_ignore_ascii_case("none") { "-".to_owned() } else { keys };
                let shown: String = shown.chars().take((WHEN_AT - VALUE_AT + 4) as usize).collect();
                spans.push(span(VALUE_AT, shown, Tone::Value));
            }
        }
        rows.push(row(if selected { Band::Selected } else { Band::Plain }, spans));
    }
    rows.push(rule());
    let (name, _, about) = ROWS[at];
    let mut lines = wrap(&format!("{about} ({name} in bindings.ini)"), (COLUMNS - 2) as usize);
    lines.resize(ABOUT_ROWS + EFFECT_ROWS, String::new());
    for line in lines.into_iter().take(ABOUT_ROWS + EFFECT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }
    let status = if mnk::enabled() { String::new() } else { "Mouse and keyboard is off this run.".to_owned() };
    rows.push(row(Band::Plain, vec![span(1, s.menu.note.clone().unwrap_or(status), Tone::Later)]));
    rows.push(rule());
    let hints = if s.menu.capture.is_some() {
        "Press the key, mouse button or wheel   Delete unbind   Esc cancel"
    } else {
        "A/Enter set key   Insert add key   Delete unbind   Left/Right page   B/Esc close"
    };
    rows.push(row(Band::Plain, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel { columns: COLUMNS, rows });
}
