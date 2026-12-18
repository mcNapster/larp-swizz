//! The Larp Swizz pages of the F10 menu (`crate::settings::menu` draws and
//! drives them): what each item is, the values chosen (kept in
//! `swizz.ini` beside settings.ini), the actions asked for (run at the next
//! tick, `super::features`) and the line an action leaves.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

pub enum Kind {
    Toggle,
    /// Choices; the first is the default.
    List(&'static [&'static str]),
    /// Runs once when chosen.
    Action,
}

pub struct Item {
    pub key: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub kind: Kind,
}

pub struct PageDef {
    pub name: &'static str,
    pub about: &'static str,
    pub items: &'static [Item],
}

const fn t(key: &'static str, label: &'static str, about: &'static str) -> Item {
    Item { key, label, about, kind: Kind::Toggle }
}
const fn l(key: &'static str, label: &'static str, about: &'static str, choices: &'static [&'static str]) -> Item {
    Item { key, label, about, kind: Kind::List(choices) }
}
const fn a(key: &'static str, label: &'static str, about: &'static str) -> Item {
    Item { key, label, about, kind: Kind::Action }
}

/// The Screen page's items and the variables they set at the start.
const SCREEN_VARS: [(&str, &str); 7] = [
    ("no_dof", "LARP_NO_DOF"),
    ("no_vignette", "LARP_NO_VIGNETTE"),
    ("no_aim_vignette", "LARP_NO_AIM_VIGNETTE"),
    ("no_dark_edges", "LARP_NO_SCREEN_GRADIENT"),
    ("no_heat_haze", "LARP_NO_HEAT_HAZE"),
    ("no_lens_flare", "LARP_NO_LENS_FLARE"),
    ("no_screen_overlay", "LARP_NO_SCREEN_OVERLAY"),
];

/// (swizz) The white rain beads: the game's, cleared on upright surfaces, or off everywhere
/// (`LARP_RAIN_BEADS`, read when the wet-weathering shaders translate: `larp_shader`
/// `emit::rainbeads`).
pub const RAIN_BEADS: &[&str] = &["game", "upright", "off"];

/// As bindings.ini says, on, or off.
pub const FILE_ON_OFF: &[&str] = &["as bindings.ini", "on", "off"];

pub const SMOKE_OPACITY: &[&str] = &["100%", "75%", "50%", "25%", "Auto"];
pub const SMOKE_THINNING: &[&str] = &["off", "a quarter", "half", "Auto"];
pub const SMOKE_DISTANCE: &[&str] = &["off", "200 m", "120 m", "80 m", "50 m"];

/// Hands the smoke settings to the renderer.
fn apply_smoke(c: &[(&'static str, usize)]) {
    let o = lookup(c, "smoke_opacity");
    let opacity = [100, 75, 50, 25, 100][o.min(4)];
    let distance = [0, 200, 120, 80, 50][lookup(c, "smoke_distance").min(4)];
    larp_gpu::framewarp::set_enabled(lookup(c, "frame_warp") == 1);
    let thin = lookup(c, "smoke_thinning").min(3) as u32;
    larp_gpu::set_smoke(opacity, o == 4, distance, thin);
    let pick = |k: &str| match lookup(c, k) { 1 => Some(true), 2 => Some(false), _ => None };
    crate::modules::gameinput::mnk::set_native_overrides(pick("native_actions"), pick("wheel_weapons"));
}

pub const DENSITY: &[&str] = &["normal", "none", "x0.25", "x0.5", "x0.75", "x1.5", "x2"];
pub const DENSITY_VALUES: [f32; 7] = [1.0, 0.0, 0.25, 0.5, 0.75, 1.5, 2.0];

pub const PAGES: &[PageDef] = &[
    PageDef {
        name: "Perf",
        about: "Fire, smoke and wrecks: what costs frames in a fight.",
        items: &[
            t("frame_warp", "Frame Warp", "Your latest mouse turn shown at once: the picture is turned by the mouse movement the game has not drawn yet, just before it goes to the screen (like NVIDIA's Reflex 2), so the camera follows the mouse without the game's delay. The HUD stays put; the edge a turn uncovers is stretched. Native mouse aim only. With frame generation, only FSR frame generation (frame_generator = fsr) is warped, generated pictures too, since larp shows each of its pictures itself; DLSS and Skodar frame generation are shown by Streamline and are not warped."),
            l("smoke_opacity", "Smoke Opacity", "How thick smoke, fire and spray are drawn. Auto thins them only while the frame rate drops below your normal (down to 40 %), and brings them back as it recovers, gliding both ways. Done where larp hands the picture to DLSS.", SMOKE_OPACITY),
            l("smoke_thinning", "Smoke Thinning", "Draws part of the smoke and spray left out, so the card blends fewer layers: real frames back in heavy smoke (fire is left whole). Auto leaves it all until frames slow below your normal, then up to about half. Smoke also looks thinner.", SMOKE_THINNING),
            l("smoke_distance", "Smoke Distance Fade", "Smoke and fire past this distance dissolve smoothly (a tenth stays at twice the distance): the far haze of a big fight goes, what is near stays. With DLSS.", SMOKE_DISTANCE),
            l("fire_guard", "Fire Guard", "Watches the game's own frame rate: when it stays under the target for 2 s, fires past 30 m are put out (their smoke fades out by itself; past 80 m it is removed at once) and scorch marks cleared. Nothing near you is touched.", &["off", "below 30 fps", "below 40 fps", "below 50 fps", "below 60 fps"]),
            l("fire_limit", "Fire Limit", "Keeps the fires within 100 m under a limit: past it the farthest are put out first (checked twice a second).", &["off", "5 fires", "10 fires", "20 fires", "40 fires"]),
            l("fire_time", "Fire Time Limit", "How long fire and explosions may burn: the ground around you (80 m) is watched in 20 m squares, a square's fire is put out that long after it started, its smoke fades as a fire burning out does, and what is left is cleared 15 s later.", &["off", "5 s", "10 s", "15 s", "20 s", "30 s"]),
            t("no_car_fires", "No Car Fires", "Cars around you (100 m) and yours don't catch fire: no engine or petrol tank fires, tanks take no damage, and flames next to them don't set them alight. Explosions still happen."),
            t("no_chain", "No Chain Explosions", "Cars around you (100 m) don't blow up from another explosion, so one car can't set off the row beside it. They still wreck."),
            l("wreck_cleanup", "Wreck Cleanup", "Wrecked cars and dead bodies 10 to 120 m from you are removed once they have been off screen this long. Nothing goes while you can see it; yours and a mission's are kept.", &["off", "5 s", "10 s", "20 s", "30 s"]),
            l("impact_size", "Bullet Impact Size", "Smaller bullet impact effects (dust, sparks, splinters): less to draw in a long gunfight.", &["normal", "x0.75", "x0.5", "x0.25"]),
            l("traffic", "Traffic Density", "How many new cars the game creates, held every frame. Cars already there stay.", DENSITY),
            l("peds", "Pedestrian Density", "How many new people the game creates, held every frame. People already there stay.", DENSITY),
            a("clear_fire", "Clear Fire Now", "Puts out every fire within 120 m and clears the smoke, flames and scorch marks there, at once."),
        ],
    },
    PageDef {
        name: "Player",
        about: "You.",
        items: &[
            l("native_actions", "Native PC Actions", "(from VODKA) The game's own PC actions on your keys, beside bindings.ini's pad buttons: H headlights, X camera shoulder, Ctrl dive underwater (Headlights, SwitchShoulder, Dive, QuickThrow and VehicleAim in bindings.ini choose the keys; none unbinds). Also tells the mouse at once when a lockpick or hotwire puzzle wants the right stick.", FILE_ON_OFF),
            a("reload_bindings", "Reload bindings.ini", "Reads bindings.ini again while you play: change keys, sensitivity or the native actions in the file (or the launcher), then choose this; no restart. A line it can't read is named and nothing changes."),
            l("wheel_weapons", "Mouse Wheel Weapons", "(from VODKA) The mouse wheel cycles your weapons on foot, and the items of the weapon wheel while it is open, through the game's own PC controls (WheelWeaponSwitch in bindings.ini).", FILE_ON_OFF),
            t("god", "God Mode", "Invincible and immune to damage (held every half second: the game's scripts reset it)."),
            t("never_wanted", "Never Wanted", "Keeps your wanted level at zero and the cap at 0 stars."),
            t("stamina", "Unlimited Stamina", "Sprint forever."),
            t("no_ragdoll", "No Ragdoll", "You don't fall over when hit, explosions included."),
            t("police_ignore", "Police Ignore You", "Police won't react to you."),
            t("everyone_ignore", "Everyone Ignores You", "No ped reacts to you."),
            t("invisible", "Invisible", "Hides your character."),
            a("heal", "Heal", "Full health and every vital."),
            a("clear_wanted", "Clear Wanted Level", "Clears your wanted level now."),
        ],
    },
    PageDef {
        name: "Vehicle",
        about: "The vehicle you are in.",
        items: &[
            t("car_god", "Indestructible", "Your vehicle takes no damage and can't burn (held every half second)."),
            t("auto_repair", "Auto Repair", "Your vehicle is repaired whenever its engine is damaged (checked every second)."),
            t("keep_clean", "Keep Clean", "No dirt on your vehicle."),
            a("fix_car", "Repair Now", "Repairs your vehicle: body, engine, tyres and dirt."),
            a("boost", "Boost", "Adds 15 m/s (about 55 km/h) to your vehicle's speed, at once."),
            a("stop_car", "Stop Dead", "Your vehicle stops where it is."),
        ],
    },
    PageDef {
        name: "Screen",
        about: "Screen effects to leave out (from VODKA, Darner and VI-Patch), and the rain beads. Each takes effect at the next start; a launch variable set by hand wins.",
        items: &[
            t("no_dof", "No Depth of Field", "Everything stays in focus: the blur behind and in front of what the camera looks at is left out (LARP_NO_DOF). Next start; only those shaders translate again."),
            t("no_vignette", "No Vignette", "No darkened screen corners in the final picture (LARP_NO_VIGNETTE). Next start."),
            t("no_aim_vignette", "No Aim & Speed Vignette", "No dark vignette and exposure shift while aiming or driving fast (LARP_NO_AIM_VIGNETTE). Next start."),
            t("no_dark_edges", "No Dark Screen Edges", "No dark gradients at the top, bottom and sides of the screen (LARP_NO_SCREEN_GRADIENT). Next start."),
            t("no_heat_haze", "No Heat Haze", "(from VODKA) No heat shimmer over hot ground, fires and exhausts: the game's own no-haze path, the sky and air left as they are (LARP_NO_HEAT_HAZE). Next start."),
            t("no_lens_flare", "No Lens Flare", "No lens flares from the sun and lights (LARP_NO_LENS_FLARE). Next start."),
            t("no_screen_overlay", "No Screen Overlay", "No whole-screen dirt and lens texture blended over the picture (LARP_NO_SCREEN_OVERLAY). Next start."),
            l("rain_beads", "Rain Beads", "The white rain beads on cars, leaves, grass and skin. Game: as drawn. Upright: gone from surfaces that do not face up (car sides and backs, most leaves), kept on ground and roofs so puddles and wet road reflections stay. Off: gone everywhere, but the game marks puddles and night road reflections the same way, so some go too (LARP_RAIN_BEADS). Next start; only the wet-surface shaders translate again.", RAIN_BEADS),
        ],
    },
    PageDef {
        name: "World",
        about: "Time, the world and its people.",
        items: &[
            l("time_scale", "Game Speed", "Slow motion, held every frame. Normal hands the speed back to the game.", &["normal", "x0.75", "x0.5", "x0.25"]),
            t("freeze_clock", "Freeze Clock", "Stops the time of day from passing."),
            a("morning", "Set 07:00", "Morning."),
            a("noon", "Set 12:00", "Noon."),
            a("sunset", "Set 19:00", "Sunset."),
            a("midnight", "Set 00:00", "Midnight."),
            t("no_cops", "No Random Police", "No ambient police patrols are created. Police sent after a wanted level still come."),
            a("clear_area", "Clear Area", "Removes the peds and vehicles within 60 m: not you, anyone riding with you, your current and last vehicle, or a mission's own."),
        ],
    },
];

struct Values {
    path: Option<PathBuf>,
    chosen: Vec<(&'static str, usize)>,
    actions: Vec<&'static str>,
    note: Option<String>,
}

static VALUES: Mutex<Values> = Mutex::new(Values { path: None, chosen: Vec::new(), actions: Vec::new(), note: None });

fn lookup(c: &[(&'static str, usize)], key: &str) -> usize {
    c.iter().find(|e| e.0 == key).map_or(0, |e| e.1)
}

fn put(c: &mut Vec<(&'static str, usize)>, key: &'static str, at: usize) {
    match c.iter_mut().find(|e| e.0 == key) {
        Some(e) => e.1 = at,
        None => c.push((key, at)),
    }
}

fn values() -> std::sync::MutexGuard<'static, Values> {
    VALUES.lock().unwrap_or_else(|e| e.into_inner())
}

fn item(key: &str) -> Option<&'static Item> {
    PAGES.iter().flat_map(|p| p.items.iter()).find(|i| i.key == key)
}

/// Reads `swizz.ini` in `dir` (key = choice text lines).
pub fn load(dir: &std::path::Path) {
    let path = dir.join("swizz.ini");
    let mut v = values();
    if let Ok(text) = std::fs::read_to_string(&path) {
        for line in text.lines() {
            let Some((k, val)) = line.split_once('=') else { continue };
            let (k, val) = (k.trim(), val.trim());
            let Some(it) = item(k) else { continue };
            let at = match it.kind {
                Kind::Toggle => usize::from(val == "on"),
                Kind::List(c) => c.iter().position(|c| *c == val).unwrap_or(0),
                Kind::Action => continue,
            };
            put(&mut v.chosen, it.key, at);
        }
        println!("swizz          menu: {} values from {}", v.chosen.len(), path.display());
    }
    // The Screen page's effects: read when shaders translate and the title is
    // patched, after this; a variable set by hand wins.
    // (VODKA's translator) its vignette strip is LARP_VIGNETTE=0: the launcher's
    // LARP_NO_VIGNETTE=1 and the Screen page's No Vignette ask for it too.
    let no_vignette = lookup(&v.chosen, "no_vignette") == 1 || std::env::var("LARP_NO_VIGNETTE").is_ok_and(|x| x == "1");
    if no_vignette && std::env::var_os("LARP_VIGNETTE").is_none() {
        // SAFETY: at settings load, before the title's threads and any translation.
        unsafe { std::env::set_var("LARP_VIGNETTE", "0") };
    }
    for (key, var) in SCREEN_VARS {
        if lookup(&v.chosen, key) == 1 && std::env::var_os(var).is_none() {
            // SAFETY: at settings load, before the title's threads and any translation.
            unsafe { std::env::set_var(var, "1") };
            println!("swizz          screen: {var}=1 ({key})");
        }
    }
    let at = lookup(&v.chosen, "rain_beads");
    if at > 0 && at < RAIN_BEADS.len() && std::env::var_os("LARP_RAIN_BEADS").is_none() {
        // SAFETY: at settings load, before the title's threads and any translation.
        unsafe { std::env::set_var("LARP_RAIN_BEADS", RAIN_BEADS[at]) };
        println!("swizz          rain beads: LARP_RAIN_BEADS={} (rain_beads)", RAIN_BEADS[at]);
    }
    apply_smoke(&v.chosen);
    v.path = Some(path);
}

fn save(v: &Values) {
    let Some(path) = &v.path else { return };
    let mut text = String::from("; Larp Swizz menu (F10, the pages after Share): written by the menu.\n");
    for p in PAGES {
        for it in p.items {
            let at = lookup(&v.chosen, it.key);
            let val = match it.kind {
                Kind::Toggle => (if at == 1 { "on" } else { "off" }).to_owned(),
                Kind::List(c) => c[at.min(c.len() - 1)].to_owned(),
                Kind::Action => continue,
            };
            text.push_str(&format!("{} = {val}\n", it.key));
        }
    }
    if let Err(e) = std::fs::write(path, text) {
        println!("swizz          menu: not written to {} ({e})", path.display());
    }
}

/// The value chosen for `key` (an index into its choices; 1 for a toggle on).
pub fn get(key: &str) -> usize {
    lookup(&values().chosen, key)
}

/// Every value at once, for a tick.
pub fn snapshot() -> HashMap<&'static str, usize> {
    values().chosen.iter().copied().collect()
}

pub fn set(key: &'static str, at: usize) {
    let mut v = values();
    if lookup(&v.chosen, key) == at {
        return;
    }
    put(&mut v.chosen, key, at);
    save(&v);
    if key.starts_with("smoke_") || matches!(key, "frame_warp" | "native_actions" | "wheel_weapons") {
        apply_smoke(&v.chosen);
    }
    println!("swizz          menu: {key} -> {}", text_of(key, at));
}

pub fn text_of(key: &str, at: usize) -> &'static str {
    match item(key).map(|i| &i.kind) {
        Some(Kind::Toggle) => {
            if at == 1 {
                "on"
            } else {
                "off"
            }
        }
        Some(Kind::List(c)) => c[at.min(c.len() - 1)],
        _ => "",
    }
}

/// Asks for action `key` at the next tick.
pub fn run(key: &'static str) {
    let mut v = values();
    if !v.actions.contains(&key) {
        v.actions.push(key);
    }
    v.note = Some(if super::natives::ready() { "Running..." } else { "The game's natives are not bound: nothing runs (see play.log)." }.to_owned());
}

pub fn take_actions() -> Vec<&'static str> {
    std::mem::take(&mut values().actions)
}

/// The line an action left, for the menu.
pub fn note() -> Option<String> {
    values().note.clone()
}

pub fn clear_note() {
    values().note = None;
}

/// Leaves a line for the menu (from the tick) and redraws it if it shows.
pub fn tell(line: String) {
    println!("swizz          {line}");
    values().note = Some(line);
    crate::settings::refresh();
}
