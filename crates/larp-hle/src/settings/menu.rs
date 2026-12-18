//! The settings menu over the game: toggled with F10, driven by a pad's
//! d-pad or left stick, A, B, X and the shoulders, by the keyboard's arrows,
//! Enter, Escape, F, Tab and the page keys (`crate::modules::gameinput`
//! gives the buttons held at each of its polls), or by the mouse: a click on
//! a tab, a row, a choice's bubble, a switch, a slider (held and dragged) or
//! a row's star, the wheel to move along the rows, and the heading held and
//! dragged to move the menu. While it is open, and until everything is let
//! go after it closes, the title is given no pad or keyboard input. Drawn
//! by `larp_gpu::overlay` (its sheet).

use std::time::{Duration, Instant};

use larp_game::settings::{Page, Target, When};
use larp_gpu::overlay::sheet::{Button, Control, Item as SheetItem, Sheet, Status, Target as Hit};
use larp_gpu::overlay::{self, Tone};

use super::{Pick, QUEUED, State, file, save, share, state};

mod controls_page;

/// The menu's actions, as bits of what is held.
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const CONFIRM: u32 = 0x10;
pub const BACK: u32 = 0x20;
pub const PREV_PAGE: u32 = 0x40;
pub const NEXT_PAGE: u32 = 0x80;
pub const TOGGLE: u32 = 0x100;
/// Not the menu's: F7 (`LARP_FIRST_PERSON_KEY`) switches the `first_person` option, menu open or not.
pub const FIRST_PERSON: u32 = 0x200;
/// X on a pad, F on the keyboard: the row under the cursor in or out of
/// the favourites.
pub const FAVOURITE: u32 = 0x400;

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);

/// Rows shown at once; the list scrolls past them.
const VISIBLE: usize = overlay::sheet::VISIBLE;
/// A change to an option whose change resets the title's frame waits this
/// long for the next press before it is made, so that stepping across its
/// values resets once.
const SETTLE: Duration = Duration::from_millis(450);

/// What the mouse is doing while its left button is held.
#[derive(Clone, Copy)]
enum Drag {
    /// Moving the menu, from this point (0..1 of the output).
    Move(f32, f32),
    /// A row's slider (the row's place among those shown), across these
    /// units.
    Slider(usize, f32, f32),
    /// Nothing more to do until it is let go.
    Done,
}

#[derive(Default)]
pub(super) struct Menu {
    open: bool,
    page: usize,
    /// Per page: the row the cursor is on and the first one shown.
    cursor: [usize; PAGE_COUNT],
    top: [usize; PAGE_COUNT],
    /// What was held at the last poll.
    held: u32,
    /// The direction repeating and when it repeats next.
    repeat: Option<(u32, Instant)>,
    /// Closed, and the title gets nothing until all is let go.
    swallow: bool,
    /// A line for the next panel (a refused change).
    note: Option<String>,
    /// The Controls page waiting for a key: the row, whether the key is
    /// added to the row's keys (else it replaces them), and whether every
    /// key has been let go since (the key that started it).
    capture: Option<(usize, bool, bool)>,
    /// Whether the menu has been opened this run (it opens on Favorites).
    opened: bool,
    /// An option's value chosen and not made yet ([`SETTLE`]): the option,
    /// its pick and when it is made.
    pending: Option<(usize, Pick, Instant)>,
    /// What is typed in the search box while searching, and the page it was
    /// started from (Esc goes back to it).
    query: Option<String>,
    search_from: usize,
    /// The typing keys held at the last poll (the search's).
    typed: Vec<bool>,
    /// (swizz) A new profile's name being typed (Save profile's + New).
    naming: Option<String>,
    /// The favourites' keys, read from favorites.txt when first wanted.
    favourites: Option<Vec<String>>,
    /// The mouse: where it was (0..1 of the output) and what its held
    /// button is doing.
    mouse_at: Option<(f32, f32)>,
    drag: Option<Drag>,
}

const PAGES: [Page; 2] = [Page::Picture, Page::Untested];
/// The pages: the options' two, Share (export and import, `share`),
/// Controls, Larp Swizz's (`crate::swizz::pages`), then Favorites.
const PAGE_COUNT: usize = 6 + SWIZZ_PAGES.len();
/// The search's results: every option and Larp Swizz item whose name (or
/// key, or description) has what is typed. Not among the tabs.
const SEARCH: usize = 5 + SWIZZ_PAGES.len();
/// The Favorites page: options and Larp Swizz items the user starred.
const FAVOURITES: usize = 4 + SWIZZ_PAGES.len();
/// The favourites before any are chosen.
const FIRST_FAVOURITES: [&str; 10] = [
    "upscaler",
    "upscaler_mode",
    "frame_generation",
    "reflex",
    "frame_rate",
    "upscaler_sharpening",
    "exposure",
    "texture_detail",
    "motion_blur",
    "hdr",
];
const SHARE: usize = 2;
/// The keys of bindings.ini, changed here (`controls_page`).
const CONTROLS: usize = 3;
/// The first of the Larp Swizz pages.
const SWIZZ: usize = 4;
use crate::swizz::pages::{self as swizz, Kind, PAGES as SWIZZ_PAGES};

fn page_name(page: usize) -> &'static str {
    match page {
        FAVOURITES => "Favorites",
        SEARCH => "Search",
        0 => "Picture",
        1 => "Untested",
        2 => "System",
        3 => "Controls",
        p => SWIZZ_PAGES[p - SWIZZ].name,
    }
}
/// The Share page's rows.
const SHARE_ROWS: [(&str, &str); 6] = [
    ("Export settings", "Writes this menu's options and your bindings.ini keys to larp-settings-export.ini beside settings.ini, to share. Nothing machine-specific: no resolution, no RTX 40 options."),
    ("Import settings", "Reads larp-settings-export.ini beside settings.ini (from a friend, or the launcher's Export): each option as this menu sets it; the keys from the next start (bindings.ini kept as bindings.ini.before-import)."),
    ("Save profile", "Saves this menu's settings as a profile in the profiles folder beside settings.ini, to load later: + New asks for a name (type it, Enter saves, Esc cancels); a saved profile picked is saved over. Click to pick, click again (or press Enter) to run. With many profiles, < and > step through them. Your keys are not in it."),
    ("Load profile", "Loads one of your saved profiles (by name) or a preset: Series X / PS5, PS5 Pro and Series S are the consoles' graphics settings as datamined from the game, Swizz is Larp Swizz's own settings (all but your resolution and card-specific options). Click one to pick it, then click it again (or press Enter) to load. Those that take effect at the next start say so."),
    ("Restart game", "Closes the game and starts it again by itself, as it was launched: for the settings that take effect at the next start. Shaders come from the cache, so it is about as quick as a normal start. Progress since the game last saved is lost, as with quitting. Press twice: once to arm, again within four seconds."),
    ("Quit game", "Closes the game and its window. This menu's settings are already saved; the game's own progress only as far as the game last saved it. Press twice: once to arm, again within four seconds to quit."),
];
/// When Quit game was pressed once.
static QUIT_ARMED: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
/// When Restart game was pressed once.
static RESTART_ARMED: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
/// (swizz) What Save profile saves to: a place in [`save_choices`] (0: a new profile).
static SAVE_PICK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// (swizz) What Load profile loads: a place in [`load_choices`].
static LOAD_PICK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// (swizz) A row of bubbles shows them all up to this many; past it, `<`, the one picked, `>`.
const CHIPS_MAX: usize = 6;
/// (swizz) The longest profile name.
const NAME_MAX: usize = 32;
/// (swizz) A restart started: no second one, however often Restart is pressed.
static RESTARTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// (swizz) The System page's rows as favourites and search results: their keys.
const SYS_KEYS: [&str; 6] = ["system_export", "system_import", "system_save_profile", "system_load_profile", "system_restart", "system_quit"];

/// (swizz) The consoles' settings, from dataminer Tex2's table of the game's per-console values
/// (reported by Notebookcheck and MP1st, 2026-11-25): PS5 and Xbox Series X identical, the
/// PS5 Pro theirs plus ray-traced shadows and more, the Series S lower. Loading one sets every
/// one of the game's quality fields to the game's own value (this build's console: Series X
/// unless the launcher says otherwise), then the preset's differences. larp's own options
/// (upscaler, frame rate, HDR, picture controls) are left as they are.
const PRESETS: [(&str, &[(&str, &str)]); 4] = [
    ("Series X / PS5", &[]),
    (
        "PS5 Pro",
        &[
            ("global_illumination_quality", "high"),
            ("bvh_quality", "ultra"),
            ("rt_directional_shadows", "high"),
            ("rt_local_shadows", "high"),
            ("rt_lod_light_shadows", "on"),
            ("shadow_alpha_shadow_quality", "high"),
            ("motion_blur_scale", "1.5"),
        ],
    ),
    (
        "Series S",
        &[
            ("directional_shadow_quality", "medium"),
            ("local_shadow_quality", "low"),
            ("texture_quality", "medium"),
            ("tessellation", "low"),
            ("hair_simulation_quality", "low"),
            ("hair_gpu_memory_budget", "low"),
            ("bvh_quality", "low"),
            ("shadow_alpha_shadow_quality", "low"),
            ("shadow_alpha_tinted_shadows", "off"),
            ("shadow_grass_shadows", "low"),
            ("tree_quality", "low"),
            ("imposter_quality", "low"),
            ("texture_streaming_quality", "low"),
            ("timecycle_quality", "low"),
            ("decoration_resolution_shift", "1"),
            ("grass_lod", "0.8"),
            ("manual_mip_bias", "-1.5"),
            ("vehicle_max_texture_quality", "medium"),
            ("vehicle_hd_count", "0"),
            ("weapon_max_texture_quality", "low"),
            ("volumetrics_lighting_quality", "low"),
            ("water_simulation_quality", "medium"),
            ("water_surface_wave_sim_quality", "medium"),
            ("water_tessellation_quality", "low"),
        ],
    ),
    // (swizz) Larp Swizz's own settings, 2026-12-17: every option of the menu (larp's own too),
    // those not listed at default. Machine-specific ones are kept as they are ([`SWIZZ_KEEPS`]).
    (
        SWIZZ_PRESET,
        &[
            ("hdr", "off"),
            ("frame_rate", "60"),
            ("upscaler", "dlss"),
            ("upscaler_mode", "quality"),
            ("frame_generation", "3x"),
            ("frame_generator", "skodar"),
            ("reflex", "boost"),
            ("texture_detail", "full"),
            ("exposure", "+1.0"),
            ("motion_blur", "on"),
            ("motion_blur_limit", "4"),
            ("motion_blur_scale", "1"),
            ("gamma", "14"),
            ("first_person", "off"),
            ("warmth", "+0.25"),
            ("contrast", "+0.05"),
            ("vibrance", "+0.3"),
            ("hdr_per_channel", "off"),
            ("hdr_mapping", "on"),
            ("desired_fps", "60"),
            ("directional_shadow_quality", "high"),
            ("global_illumination_quality", "high"),
            ("lighting_quality", "ultra"),
            ("local_shadow_quality", "high"),
            ("mirror_quality", "high"),
            ("particle_quality", "ultra"),
            ("reflection_quality", "ultra"),
            ("subsurface_scatter_quality", "ultra"),
            ("tessellation", "ultra"),
            ("texture_quality", "ultra"),
            ("volumetrics_quality", "ultra"),
            ("water_quality", "high"),
            ("alpha_transmission", "medium"),
            ("bvh_quality", "medium"),
            ("damage_models_enabled", "on"),
            ("decal_quality", "ultra"),
            ("deepsurface_quality", "ultra"),
            ("directional_screen_space_shadow_quality", "0"),
            ("fur_display_quality", "ultra"),
            ("grass_lod", "1"),
            ("hair_gpu_memory_budget", "ultra"),
            ("hair_simulation_quality", "ultra"),
            ("lod_scale", "1.5"),
            ("tex_lod_scale_global", "1"),
            ("tex_lod_scale_mat_low", "1"),
            ("max_tex_upgrades_per_frame", "2"),
            ("ped_max_texture_quality", "ultra"),
            ("ped_prop_max_texture_quality", "ultra"),
            ("pom_quality", "ultra"),
            ("rt_directional_shadows", "medium"),
            ("rt_local_shadows", "default"), // "off" is not one of its values; the game took its own
            ("rt_lod_light_shadows", "off"),
            ("rt_dynamic_shadows", "off"),
            ("shadow_alpha_shadow_quality", "high"),
            ("shadow_alpha_tinted_shadows", "on"),
            ("shadow_grass_shadows", "high"),
            ("shadow_long_shadows", "on"),
            ("shadow_particle_shadows", "on"),
            ("shadow_soft_shadows", "ultra"),
            ("vehicle_lod_bias", "1"),
            ("vehicle_max_texture_quality", "ultra"),
            ("volumetrics_lighting_quality", "ultra"),
            ("volumetrics_raymarch_resolution_unclamped", "on"),
            ("water_lighting_quality", "high"),
            ("water_reflection_ssr", "on"),
            ("water_simulation_quality", "high"),
            ("water_surface_wave_sim_quality", "high"),
            ("water_tessellation_quality", "high"),
            ("weapon_max_texture_quality", "ultra"),
            ("map_msaa", "on"),
            ("timecycle_quality", "ultra"),
            ("manual_mip_bias", "-2"),
        ],
    ),
];
/// The name of the preset that is the author's whole settings.
const SWIZZ_PRESET: &str = "Swizz";
/// (swizz) The Swizz pages' choices [`SWIZZ_PRESET`] also sets (an index into each item's
/// choices): Rain Beads upright.
const SWIZZ_PAGE_VALUES: &[(&str, usize)] = &[("rain_beads", 1)];
/// What loading [`SWIZZ_PRESET`] leaves as it is: the screen's and the card's own (the export's
/// exclusions) and the HDR screen's brightness.
const SWIZZ_KEEPS: &[&str] = &["resolution", "dlss_mfg_unlock", "mfg_unlocker", "hdr_peak", "hdr_paper_white"];

/// (swizz) A profile, or a preset ([`PRESETS`], by its place).
#[derive(Clone, PartialEq)]
enum Choice {
    New,
    Profile(String),
    Preset(usize),
}

impl Choice {
    fn text(&self) -> String {
        match self {
            Choice::New => "+ New".to_owned(),
            Choice::Profile(name) => name.clone(),
            Choice::Preset(n) => PRESETS[*n].0.to_owned(),
        }
    }
}

/// (swizz) The folder of the saved profiles, beside settings.ini.
fn profiles_dir(s: &State) -> std::path::PathBuf {
    s.path.parent().unwrap_or(std::path::Path::new(".")).join("profiles")
}

/// (swizz) The saved profiles' names (their files' names without `.ini`), A to Z.
fn profile_names(s: &State) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(profiles_dir(s))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            (path.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")))
                .then(|| path.file_stem().map(|n| n.to_string_lossy().into_owned()))
                .flatten()
        })
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// (swizz) What Save profile offers: a new profile, then the saved ones (saved over).
fn save_choices(s: &State) -> Vec<Choice> {
    std::iter::once(Choice::New).chain(profile_names(s).into_iter().map(Choice::Profile)).collect()
}

/// (swizz) What Load profile offers: the saved profiles, then the presets.
fn load_choices(s: &State) -> Vec<Choice> {
    profile_names(s).into_iter().map(Choice::Profile).chain((0..PRESETS.len()).map(Choice::Preset)).collect()
}

/// (swizz) The choice picked in `list` by `cell`.
fn picked(list: &[Choice], cell: &std::sync::atomic::AtomicUsize) -> (usize, Choice) {
    let at = cell.load(std::sync::atomic::Ordering::Relaxed).min(list.len().saturating_sub(1));
    (at, list.get(at).cloned().unwrap_or(Choice::New))
}

/// (swizz) A row's bubbles for `list` with `at` picked: all of them up to [`CHIPS_MAX`], else
/// `<`, the one picked and `>`. With what each bubble does: pick a place, or step by -1 / +1.
fn chips_for(list: &[Choice], at: usize) -> (Vec<String>, usize, Vec<Result<usize, isize>>) {
    if list.len() <= CHIPS_MAX {
        return (list.iter().map(Choice::text).collect(), at, (0..list.len()).map(Ok).collect());
    }
    (
        vec!["<".to_owned(), format!("{} ({}/{})", list[at].text(), at + 1, list.len()), ">".to_owned()],
        1,
        vec![Err(-1), Ok(at), Err(1)],
    )
}

/// (swizz) A name typed for a file: letters, digits, spaces, `-` and `_`, trimmed.
fn clean_name(name: &str) -> String {
    let kept: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_')).take(NAME_MAX).collect();
    kept.trim().to_owned()
}

/// Loads console preset `p` ([`PRESETS`]).
fn load_preset(s: &mut State, p: usize) -> String {
    let (name, values) = PRESETS[p];
    let (mut set, mut fixed) = (0, 0);
    for o in 0..s.opts.len() {
        let def = s.opts[o].def;
        let whole = name == SWIZZ_PRESET;
        if (!whole && !matches!(def.target, larp_game::settings::Target::Field { .. }))
            || def.at_launch()
            || (whole && SWIZZ_KEEPS.iter().any(|k| k.eq_ignore_ascii_case(def.key)))
        {
            continue;
        }
        if s.opts[o].env.is_some() {
            fixed += 1;
            continue;
        }
        let to = match values.iter().find(|(k, _)| k.eq_ignore_ascii_case(def.key)) {
            Some((_, v)) => match super::parse(def, v) {
                Some(p) => p,
                None => continue,
            },
            None => None,
        };
        if s.opts[o].wanted != to {
            change(s, o, to);
            set += 1;
        }
    }
    if name == SWIZZ_PRESET {
        // and the Swizz pages' own choices it sets
        for &(key, at) in SWIZZ_PAGE_VALUES {
            if swizz::get(key) != at {
                swizz::set(key, at);
                set += 1;
            }
        }
    }
    let fixed = if fixed > 0 { format!(" {fixed} fixed by an environment variable were left.") } else { String::new() };
    if name == SWIZZ_PRESET {
        return format!("Loaded Larp Swizz's settings: {set} options changed (your resolution, HDR screen brightness and card-specific options are kept; some take effect at the next start).{fixed}");
    }
    format!("Loaded the {name} preset: {set} options changed (the consoles run at 30 fps, 1440p to 4K; Series S 720p to 1080p; your frame rate and upscaler are kept).{fixed}")
}
/// (swizz) How this process was launched, taken first thing in `main`
/// ([`remember_launch`]), for Restart game: its program, arguments, folder and environment.
static LAUNCH: std::sync::OnceLock<(std::path::PathBuf, Vec<std::ffi::OsString>, std::path::PathBuf, Vec<(std::ffi::OsString, std::ffi::OsString)>)> =
    std::sync::OnceLock::new();

/// Keeps how this process was launched (call first thing in `main`, before anything sets a
/// variable), and waits for the game it restarts to be gone (`LARP_RESTART_WAIT`, its process
/// id, set by Restart game; up to 30 s).
pub fn remember_launch() {
    let wait = std::env::var("LARP_RESTART_WAIT").ok().and_then(|v| v.trim().parse::<u32>().ok());
    let env: Vec<_> = std::env::vars_os().filter(|(k, _)| k != "LARP_RESTART_WAIT").collect();
    if let (Ok(exe), Ok(dir)) = (std::env::current_exe(), std::env::current_dir()) {
        let _ = LAUNCH.set((exe, std::env::args_os().skip(1).collect(), dir, env));
    }
    if let Some(pid) = wait {
        // SAFETY: `std::env::remove_var` before any other thread of ours runs.
        unsafe { std::env::remove_var("LARP_RESTART_WAIT") };
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
        // SAFETY: a process handle opened and closed here.
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if !h.is_null() {
                WaitForSingleObject(h, 30_000);
                CloseHandle(h);
            }
        }
    }
}

/// Restart game: armed by the first press; the second within four seconds starts the game
/// again as it was launched (waiting for this one to end) and closes this one as Quit does.
fn restart() -> String {
    let mut armed = RESTART_ARMED.lock().unwrap_or_else(|e| e.into_inner());
    if !armed.is_some_and(|at| at.elapsed() < Duration::from_secs(4)) {
        *armed = Some(Instant::now());
        return "Press Restart game again within four seconds to restart the game.".to_owned();
    }
    *armed = None;
    if RESTARTING.load(std::sync::atomic::Ordering::Relaxed) {
        return "Already restarting: the game closes and starts again by itself.".to_owned();
    }
    let Some((exe, args, dir, env)) = LAUNCH.get() else {
        return "Not restarted: how the game was launched is not known. Quit and start it again.".to_owned();
    };
    use std::os::windows::process::CommandExt;
    let command = |flags: u32| {
        let mut c = std::process::Command::new(exe);
        c.args(args).current_dir(dir).env_clear().envs(env.iter().map(|(k, v)| (k, v)));
        c.env("LARP_RESTART_WAIT", std::process::id().to_string());
        c.creation_flags(flags);
        c.spawn()
    };
    // Out of the launcher's job if it has one (so this process ending does not end it), else in it.
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    match command(CREATE_BREAKAWAY_FROM_JOB).or_else(|_| command(0)) {
        Ok(child) => {
            RESTARTING.store(true, std::sync::atomic::Ordering::Relaxed);
            tracing::info!(pid = child.id(), "settings menu: Restart game: the game started again; this one closes");
            drop(armed);
            end_now();
            "Restarting the game...".to_owned()
        }
        Err(e) => format!("Not restarted ({e}). Quit and start it again."),
    }
}

/// The file of profile `name` beside settings.ini.
fn profile_path(s: &State, name: &str) -> std::path::PathBuf {
    profiles_dir(s).join(format!("{name}.ini"))
}

/// Save profile: this menu's options into profile `name`'s file.
fn save_profile(s: &State, name: &str) -> String {
    let slot = clean_name(name);
    if slot.is_empty() {
        return "Not saved: the name has no letters or digits.".to_owned();
    }
    let path = profile_path(s, &slot);
    let settings: Vec<(&str, String)> = s
        .opts
        .iter()
        .filter(|o| !o.def.at_launch())
        .map(|o| (o.def.key, o.wanted.map_or_else(|| "default".to_owned(), |i| o.def.choices[i].text.to_owned())))
        .collect();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match save(&path, &share::render(&settings, None)) {
        Ok(()) => format!("Saved profile {slot} ({} options) to {}.", settings.len(), path.display()),
        Err(e) => format!("Profile {slot} not saved: {} ({e}).", path.display()),
    }
}

/// Load profile: the profile's file (or the preset) picked into the options, as the menu sets them.
fn load_profile(s: &mut State) -> String {
    let slot = match picked(&load_choices(s), &LOAD_PICK).1 {
        Choice::Preset(n) => return load_preset(s, n),
        Choice::Profile(name) => name,
        Choice::New => return "No profile saved yet.".to_owned(),
    };
    let path = profile_path(s, &slot);
    if !path.exists() {
        return format!("Profile {slot} is empty: save one first.");
    }
    let shared = match share::read(&path).and_then(|t| share::parse(&t)) {
        Ok(shared) => shared,
        Err(e) => return format!("Profile {slot} not loaded: {e}."),
    };
    let (mut set, mut later) = (0, 0);
    for (key, value) in &shared.settings {
        let found = s.opts.iter().position(|o| o.def.key.eq_ignore_ascii_case(key) && !o.def.at_launch());
        let pick = found.filter(|&o| s.opts[o].env.is_none()).and_then(|o| super::parse(s.opts[o].def, value).map(|p| (o, p)));
        if let Some((o, p)) = pick {
            if s.opts[o].wanted != p {
                if matches!(s.opts[o].when(s.live), When::Start(_)) || s.opts[o].def.label.contains("(next start)") {
                    later += 1;
                }
                change(s, o, p);
                set += 1;
            }
        }
    }
    let restart = if later > 0 { format!(" {later} of them take effect at the next start (Restart game).") } else { String::new() };
    format!("Loaded profile {slot}: {set} options changed.{restart}")
}

/// A row of a page of settings: one of the file's options (by index into
/// the state's) or a Larp Swizz item.
#[derive(Clone, Copy)]
enum Entry {
    Opt(usize),
    Swz(&'static swizz::Item),
    /// (swizz) A row of the System page, by its place in [`SHARE_ROWS`].
    Sys(usize),
}

/// Whether `page` is a page of [`Entry`] rows.
fn of_entries(page: usize) -> bool {
    page < PAGES.len() || page >= SWIZZ
}

/// The rows of page `page` (one of [`of_entries`]): the options not given
/// at the launch alone, a Larp Swizz page's items, or the favourites.
fn entries(s: &mut State, page: usize) -> Vec<Entry> {
    if page == SEARCH {
        return search(s);
    }
    if page == FAVOURITES {
        let keys = favourites(s).clone();
        return keys.iter().filter_map(|k| find(s, k)).collect();
    }
    if page >= SWIZZ {
        return SWIZZ_PAGES[page - SWIZZ].items.iter().map(Entry::Swz).collect();
    }
    if page >= PAGES.len() {
        return Vec::new();
    }
    (0..s.opts.len())
        .filter(|&i| s.opts[i].def.page == PAGES[page] && !s.opts[i].def.at_launch())
        .map(Entry::Opt)
        .collect()
}

/// The search's results: names (and keys) that have the query first, then
/// descriptions that have it.
fn search(s: &State) -> Vec<Entry> {
    let query = s.menu.query.as_deref().unwrap_or("").trim().to_lowercase();
    let all = (0..s.opts.len())
        .filter(|&o| !s.opts[o].def.at_launch())
        .map(Entry::Opt)
        .chain(SWIZZ_PAGES.iter().flat_map(|p| p.items.iter()).map(Entry::Swz))
        .chain((0..SHARE_ROWS.len()).map(Entry::Sys));
    let (mut named, mut described) = (Vec::new(), Vec::new());
    for e in all {
        let (label, key, about) = match e {
            Entry::Opt(o) => (s.opts[o].def.label, s.opts[o].def.key, s.opts[o].def.about),
            Entry::Swz(i) => (i.label, i.key, i.about),
            Entry::Sys(i) => (SHARE_ROWS[i].0, SYS_KEYS[i], SHARE_ROWS[i].1),
        };
        if query.is_empty() || label.to_lowercase().contains(&query) || key.replace('_', " ").contains(&query) {
            named.push(e);
        } else if query.len() >= 3 && about.to_lowercase().contains(&query) {
            described.push(e);
        }
    }
    named.extend(described);
    named
}

/// The search opened (from `/`, or a click on its box): what is typed from
/// now on goes into it.
fn start_search(s: &mut State) {
    flush(s);
    if s.menu.page != SEARCH {
        s.menu.search_from = s.menu.page;
    }
    s.menu.query = Some(s.menu.query.take().unwrap_or_default());
    s.menu.page = SEARCH;
    s.menu.cursor[SEARCH] = 0;
    s.menu.top[SEARCH] = 0;
    s.menu.typed = typing_keys();
}

/// The search closed: back to the page it was started from.
fn end_search(s: &mut State) {
    flush(s);
    s.menu.query = None;
    s.menu.page = s.menu.search_from;
}

/// The keys typed into the search, as held now: letters, digits, Space,
/// Backspace, Delete (clears it) and the minus sign.
fn typing_keys() -> Vec<bool> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let mut held = vec![false; 256];
    for vk in (0x30..=0x39).chain(0x41..=0x5A).chain([0x20, 0x08, 0x2E, 0xBD, 0x6D]) {
        // SAFETY: a plain Win32 query.
        held[vk] = unsafe { GetAsyncKeyState(vk as i32) } < 0;
    }
    held
}

/// The search's share of a poll: keys newly pressed typed into it. True if
/// it changed.
fn type_search(s: &mut State) -> bool {
    let now = typing_keys();
    let mut was = std::mem::replace(&mut s.menu.typed, now.clone());
    was.resize(256, false);
    let Some(query) = s.menu.query.as_mut() else { return false };
    let mut changed = false;
    for vk in 0..256usize {
        if !now[vk] || was[vk] {
            continue;
        }
        match vk {
            0x08 => {
                query.pop();
            }
            0x2E => query.clear(),
            0x20 => query.push(' '),
            0xBD | 0x6D => query.push('-'),
            v if (0x30..=0x39).contains(&v) || (0x41..=0x5A).contains(&v) => query.push((v as u8 as char).to_ascii_lowercase()),
            _ => continue,
        }
        changed = true;
    }
    if changed {
        s.menu.cursor[SEARCH] = 0;
        s.menu.top[SEARCH] = 0;
    }
    changed
}

/// The row whose key is `key`.
fn find(s: &State, key: &str) -> Option<Entry> {
    if let Some(o) = s.opts.iter().position(|o| o.def.key == key && !o.def.at_launch()) {
        return Some(Entry::Opt(o));
    }
    if let Some(i) = SYS_KEYS.iter().position(|k| *k == key) {
        return Some(Entry::Sys(i));
    }
    SWIZZ_PAGES.iter().flat_map(|p| p.items.iter()).find(|i| i.key == key).map(Entry::Swz)
}

fn key_of(s: &State, e: Entry) -> &'static str {
    match e {
        Entry::Opt(o) => s.opts[o].def.key,
        Entry::Swz(i) => i.key,
        Entry::Sys(i) => SYS_KEYS[i],
    }
}

/// favorites.txt beside settings.ini: a key a line.
fn favourites_path(s: &State) -> std::path::PathBuf {
    s.path.with_file_name("favorites.txt")
}

fn favourites(s: &mut State) -> &Vec<String> {
    if s.menu.favourites.is_none() {
        let read = std::fs::read_to_string(favourites_path(s)).ok().map(|t| {
            t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_owned).collect::<Vec<_>>()
        });
        s.menu.favourites = Some(read.unwrap_or_else(|| FIRST_FAVOURITES.iter().map(|k| (*k).to_owned()).collect()));
    }
    s.menu.favourites.as_ref().expect("just read")
}

/// The row in or out of the favourites, written to favorites.txt at once.
fn toggle_favourite(s: &mut State, e: Entry) {
    let key = key_of(s, e);
    let mut list = favourites(s).clone();
    let added = match list.iter().position(|k| k == key) {
        Some(at) => {
            list.remove(at);
            false
        }
        None => {
            list.push(key.to_owned());
            true
        }
    };
    let text = format!("# The F10 menu's Favorites page, a key a line, in its order.\n{}\n", list.join("\n"));
    let saved = save(&favourites_path(s), &text);
    s.menu.favourites = Some(list);
    let label = match e {
        Entry::Opt(o) => s.opts[o].def.label,
        Entry::Swz(i) => i.label,
        Entry::Sys(i) => SHARE_ROWS[i].0,
    };
    s.menu.note = Some(match saved {
        Ok(()) => format!("{label}: {} Favorites.", if added { "added to" } else { "taken out of" }),
        Err(e) => format!("Favorites not written ({e})."),
    });
    // The cursor stays on the page.
    let n = entries(s, FAVOURITES).len();
    let c = &mut s.menu.cursor[FAVOURITES];
    *c = (*c).min(n.saturating_sub(1));
}

fn is_favourite(s: &mut State, e: Entry) -> bool {
    let key = key_of(s, e);
    favourites(s).iter().any(|k| k == key)
}

/// Where `pick` stands in an option's picks: the default first.
fn index(pick: Pick) -> usize {
    pick.map_or(0, |i| i + 1)
}

fn pick(index: usize) -> Pick {
    index.checked_sub(1)
}

/// The pages as their tabs stand: Favorites, Picture, Larp Swizz's,
/// Controls, Share and Untested.
fn order() -> Vec<usize> {
    let mut pages = vec![FAVOURITES, 0];
    pages.extend(SWIZZ..SWIZZ + SWIZZ_PAGES.len());
    pages.extend([CONTROLS, SHARE, 1]);
    pages
}

/// The page `by` tabs from the current one, round the ends.
fn turn_page(s: &mut State, by: isize) {
    flush(s);
    let pages = order();
    let at = pages.iter().position(|&p| p == s.menu.page).unwrap_or(0) as isize;
    let n = pages.len() as isize;
    s.menu.page = pages[((at + by) % n + n) as usize % pages.len()];
}

/// Makes a change waiting to settle, if any.
fn flush(s: &mut State) {
    if let Some((o, to, _)) = s.menu.pending.take() {
        change(s, o, to);
    }
}

/// The cursor's row stays in view on `page`, `n` rows long.
fn keep_in_view(s: &mut State, page: usize, n: usize) {
    let at = s.menu.cursor[page].min(n.saturating_sub(1));
    s.menu.cursor[page] = at;
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
    *top = (*top).min(n.saturating_sub(VISIBLE));
}

/// The rows' count on `page`.
fn rows_on(s: &mut State, page: usize) -> usize {
    match page {
        SHARE => SHARE_ROWS.len(),
        CONTROLS => controls_page::ROWS.len(),
        p => entries(s, p).len(),
    }
}

/// The menu's share of a poll of the input: `held`, the actions held now,
/// and whether anything at all is pressed. True if the title is to get no
/// input from this poll.
pub fn input(held: u32, anything: bool) -> bool {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return false;
    };
    if s.menu.open && s.menu.capture.is_some() {
        s.menu.held = held;
        if controls_page::capture_poll(s) {
            show(s);
        }
        return true;
    }
    if s.menu.open && s.menu.page == CONTROLS && controls_page::side_keys(s) {
        show(s);
        return true;
    }
    let pressed = held & !s.menu.held;
    s.menu.held = held;
    if pressed & FIRST_PERSON != 0
        && let Some(o) = s.opts.iter().position(|o| o.def.target == Target::FirstPerson)
    {
        // Its choices are off, on.
        change(s, o, Some(usize::from(!crate::firstperson::on())));
        if s.menu.open {
            show(s);
        }
    }
    if pressed & TOGGLE != 0 {
        if s.menu.open {
            close(s);
        } else {
            s.menu.open = true;
            s.menu.swallow = false;
            s.menu.drag = Some(Drag::Done);
            show_cursor();
            if !s.menu.opened {
                s.menu.opened = true;
                s.menu.page = FAVOURITES;
            }
            show(s);
        }
        return true;
    }
    if !s.menu.open {
        if s.menu.swallow && anything {
            return true;
        }
        s.menu.swallow = false;
        return false;
    }
    let now = Instant::now();
    let mut redraw = false;
    if s.menu.pending.is_some_and(|(_, _, at)| now >= at) {
        flush(s);
        redraw = true;
    }
    redraw |= mouse_poll(s);
    if s.menu.naming.is_some() {
        // Typing a profile's name: every key is the name's, Enter and Esc end it.
        let ends = pressed & (CONFIRM | BACK);
        if type_name(s, ends) || ends != 0 {
            show(s);
        }
        return true;
    }
    if s.menu.page == SEARCH {
        redraw |= type_search(s);
    } else if slash_pressed(&mut s.menu.typed) {
        start_search(s);
        redraw = true;
    }
    let mut act = pressed;
    // Typing in the search: F is a letter there, not Favorite.
    if s.menu.page == SEARCH {
        act &= !FAVOURITE;
    }
    match s.menu.repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            s.menu.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => s.menu.repeat = None,
        Some((d, at)) if now >= at => {
            act |= d;
            s.menu.repeat = Some((d, now + REPEAT_EVERY));
        }
        _ => {}
    }
    if act != 0 {
        act_on(s, act);
        redraw = true;
    }
    if redraw && s.menu.open {
        show(s);
    }
    true
}

/// `/` newly pressed (kept in the typing keys' last slot for `/`).
fn slash_pressed(typed: &mut Vec<bool>) -> bool {
    typed.resize(256, false);
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    // SAFETY: a plain Win32 query.
    let now = unsafe { GetAsyncKeyState(0xBF) } < 0 || unsafe { GetAsyncKeyState(0x6F) } < 0;
    let was = std::mem::replace(&mut typed[0xBF], now);
    now && !was
}

/// The cursor put in the middle of the game's window as the menu opens, so
/// that it shows at once (the window gives it the arrow while the menu is
/// open: `gameinput::mnk::window_message`).
fn show_cursor() {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging as wm;
    // SAFETY: plain Win32 calls on a window of this process.
    unsafe {
        let hwnd = wm::GetForegroundWindow();
        let mut pid = 0;
        wm::GetWindowThreadProcessId(hwnd, &mut pid);
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if hwnd.is_null() || pid != std::process::id() || wm::GetClientRect(hwnd, &mut rect) == 0 {
            return;
        }
        let mut middle = POINT { x: rect.right / 2, y: rect.bottom / 2 };
        if ClientToScreen(hwnd, &mut middle) != 0 {
            wm::SetCursorPos(middle.x, middle.y);
        }
    }
}

/// The cursor over the game's window (0..1 of its client area) and whether
/// the left button is held; none while another window is in front.
fn mouse() -> Option<((f32, f32), bool)> {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows_sys::Win32::UI::WindowsAndMessaging as wm;
    // SAFETY: plain Win32 queries of a window of this process.
    unsafe {
        let hwnd = wm::GetForegroundWindow();
        let mut pid = 0;
        wm::GetWindowThreadProcessId(hwnd, &mut pid);
        if hwnd.is_null() || pid != std::process::id() {
            return None;
        }
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let mut at = POINT { x: 0, y: 0 };
        if wm::GetClientRect(hwnd, &mut rect) == 0 || rect.right <= 0 || rect.bottom <= 0 || wm::GetCursorPos(&mut at) == 0 || ScreenToClient(hwnd, &mut at) == 0 {
            return None;
        }
        let down = GetAsyncKeyState(0x01) < 0;
        Some(((at.x as f32 / rect.right as f32, at.y as f32 / rect.bottom as f32), down))
    }
}

/// The mouse's share of a poll while the menu is open: the wheel, a press,
/// a drag and the row under the cursor. True if the menu is to be drawn
/// again.
fn mouse_poll(s: &mut State) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    let wheel = crate::modules::gameinput::mnk::MENU_WHEEL.swap(0, Relaxed);
    let Some(((nx, ny), down)) = mouse() else {
        s.menu.drag = None;
        return false;
    };
    let mut redraw = false;
    if wheel != 0 {
        let notches = (wheel.abs() / 120).clamp(1, 6);
        let act = if wheel > 0 { UP } else { DOWN };
        for _ in 0..notches {
            act_on(s, act);
        }
        redraw = true;
    }
    let moved = s.menu.mouse_at.is_none_or(|(x, y)| (x - nx).abs() + (y - ny).abs() > 0.001);
    match (down, s.menu.drag) {
        (true, None) => {
            s.menu.drag = Some(Drag::Done);
            redraw |= press(s, nx, ny);
        }
        (true, Some(Drag::Move(x0, y0))) => {
            tracing::debug!(dx = nx - x0, dy = ny - y0, "settings menu: moved");
            overlay::sheet_move(nx - x0, ny - y0);
            s.menu.drag = Some(Drag::Move(nx, ny));
        }
        (true, Some(Drag::Slider(row, x0, x1))) if moved => {
            if let Some((ux, _)) = overlay::sheet_point(nx, ny) {
                redraw |= slide(s, row, (ux - x0) / (x1 - x0).max(1.0));
            }
        }
        (false, Some(_)) => s.menu.drag = None,
        _ => {}
    }
    // The row under a moving cursor is the cursor's.
    if moved && !down && let Some((Hit::Row(r), _, _)) = overlay::sheet_hit(nx, ny) {
        let page = s.menu.page;
        let at = s.menu.top[page] + r;
        if at < rows_on(s, page) && s.menu.cursor[page] != at {
            flush(s);
            s.menu.cursor[page] = at;
            redraw = true;
        }
    }
    s.menu.mouse_at = Some((nx, ny));
    redraw
}

/// A press of the left button at (nx, ny): what it is on is done.
fn press(s: &mut State, nx: f32, ny: f32) -> bool {
    let found = overlay::sheet_hit(nx, ny);
    tracing::debug!(nx, ny, ?found, "settings menu: mouse press");
    let Some((hit, ux, uy)) = found else { return false };
    let page = s.menu.page;
    let row_at = |s: &State, r: usize| s.menu.top[page] + r;
    s.menu.note = None;
    match hit {
        Hit::Drag => {
            s.menu.drag = Some(Drag::Move(nx, ny));
            return false;
        }
        Hit::Tab(i) => {
            flush(s);
            s.menu.query = None;
            if let Some(&p) = order().get(i) {
                s.menu.page = p;
            }
        }
        Hit::TabStep(by) => turn_page(s, by),
        Hit::Search => {
            if page == SEARCH {
                end_search(s);
            } else {
                start_search(s);
            }
        }
        Hit::Scroll(y0, y1) => {
            let n = rows_on(s, page);
            let f = ((uy - y0) / (y1 - y0).max(1.0)).clamp(0.0, 1.0);
            s.menu.cursor[page] = ((f * n.saturating_sub(1) as f32).round() as usize).min(n.saturating_sub(1));
            keep_in_view(s, page, n);
        }
        Hit::Row(r) => {
            flush(s);
            s.menu.cursor[page] = row_at(s, r);
        }
        Hit::Run(r) => {
            s.menu.cursor[page] = row_at(s, r);
            act_on(s, CONFIRM);
        }
        Hit::Switch(r) => {
            s.menu.cursor[page] = row_at(s, r);
            act_on(s, CONFIRM);
        }
        Hit::Star(r) if page == SHARE => {
            s.menu.cursor[page] = r.min(SHARE_ROWS.len() - 1);
            toggle_favourite(s, Entry::Sys(r.min(SHARE_ROWS.len() - 1)));
        }
        Hit::Chip(r, i) if page == SHARE => {
            s.menu.cursor[page] = r.min(SHARE_ROWS.len() - 1);
            share_choose(s, r.min(SHARE_ROWS.len() - 1), i);
        }
        Hit::Star(r) => {
            if of_entries(page) && let Some(&e) = entries(s, page).get(row_at(s, r)) {
                s.menu.cursor[page] = row_at(s, r);
                toggle_favourite(s, e);
            }
        }
        Hit::Chip(r, i) => {
            s.menu.cursor[page] = row_at(s, r);
            if of_entries(page) && let Some(&e) = entries(s, page).get(row_at(s, r)) {
                choose(s, e, i);
            }
        }
        Hit::Slider(r, x0, x1) => {
            s.menu.cursor[page] = row_at(s, r);
            s.menu.drag = Some(Drag::Slider(r, x0, x1));
            slide(s, r, (ux - x0) / (x1 - x0).max(1.0));
        }
    }
    true
}

/// A slider's row set to the choice nearest `f` (0 to 1) of its length.
fn slide(s: &mut State, row: usize, f: f32) -> bool {
    let page = s.menu.page;
    if !of_entries(page) {
        return false;
    }
    let Some(&Entry::Opt(o)) = entries(s, page).get(s.menu.top[page] + row) else { return false };
    if s.opts[o].env.is_some() {
        return false;
    }
    let n = s.opts[o].def.choices.len();
    let to = Some(((f.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize).min(n - 1));
    if shown_pick(s, o) == to {
        return false;
    }
    set_value(s, o, to);
    true
}

fn close(s: &mut State) {
    flush(s);
    s.menu.open = false;
    s.menu.repeat = None;
    s.menu.note = None;
    s.menu.capture = None;
    s.menu.drag = None;
    s.menu.naming = None;
    s.menu.swallow = true;
    overlay::hide();
}

fn act_on(s: &mut State, act: u32) {
    let page = s.menu.page;
    if page == SHARE {
        act_on_share(s, act);
        return;
    }
    if page == CONTROLS {
        controls_page::act(s, act);
        return;
    }
    if page == SEARCH && act & (BACK | PREV_PAGE | NEXT_PAGE) != 0 {
        end_search(s);
        if act & BACK != 0 {
            return;
        }
    }
    let page = s.menu.page;
    let list = entries(s, page);
    if act & PREV_PAGE != 0 {
        s.menu.note = None;
        turn_page(s, -1);
        return;
    }
    if act & NEXT_PAGE != 0 {
        s.menu.note = None;
        turn_page(s, 1);
        return;
    }
    if act & BACK != 0 {
        close(s);
        return;
    }
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let Some(&e) = list.get(at) else { return };
    if act & (UP | DOWN) != 0 {
        s.menu.note = None;
        swizz::clear_note();
        flush(s);
        let n = list.len();
        s.menu.cursor[page] = if act & UP != 0 { (at + n - 1) % n } else { (at + 1) % n };
    } else if act & FAVOURITE != 0 {
        toggle_favourite(s, e);
    } else if act & (LEFT | RIGHT | CONFIRM) != 0 {
        s.menu.note = None;
        step(s, e, act);
    }
    let n = entries(s, page).len();
    keep_in_view(s, page, n);
}

/// Left, Right or A on row `e`: the choice before or after (A goes round),
/// a switch turned, an action run.
fn step(s: &mut State, e: Entry, act: u32) {
    match e {
        Entry::Opt(o) => {
            if let Some(var) = s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
                s.menu.note = Some(format!("Fixed by {var} in the environment: not changed here."));
                return;
            }
            let def = s.opts[o].def;
            let shown = shown_pick(s, o);
            // A switch's two choices, without the default between them.
            if is_switch(def.choices) && let Some(i) = shown {
                set_value(s, o, Some(1 - i.min(1)));
                return;
            }
            let slider = is_slider(def.choices);
            // Left of a slider's first choice: its default.
            if slider && act & LEFT != 0 && shown.is_some_and(|i| i == 0) {
                set_value(s, o, None);
                return;
            }
            let (n, cur) = if slider { (def.choices.len(), shown.unwrap_or(0)) } else { (def.choices.len() + 1, index(shown)) };
            let next = if act & LEFT != 0 {
                cur.saturating_sub(1)
            } else if act & RIGHT != 0 {
                (cur + 1).min(n - 1)
            } else {
                (cur + 1) % n
            };
            // From a slider's default: its first choice.
            let next = if slider && shown.is_none() { 0 } else { next };
            if next != cur || (slider && shown.is_none()) {
                set_value(s, o, if slider { Some(next) } else { pick(next) });
            }
        }
        Entry::Swz(item) => {
            let cur = swizz::get(item.key);
            match item.kind {
                Kind::Toggle => swizz::set(item.key, 1 - cur.min(1)),
                Kind::List(c) => {
                    let next = if act & LEFT != 0 {
                        cur.saturating_sub(1)
                    } else if act & RIGHT != 0 {
                        (cur + 1).min(c.len() - 1)
                    } else {
                        (cur + 1) % c.len()
                    };
                    if next != cur {
                        swizz::set(item.key, next);
                    }
                }
                Kind::Action => {
                    if act & CONFIRM != 0 {
                        swizz::run(item.key);
                    }
                }
            }
        }
        Entry::Sys(row) => share_act(s, row, act),
    }
}

/// Row `e`'s bubble `i` chosen (an option's bubbles: the default, then its
/// choices).
fn choose(s: &mut State, e: Entry, i: usize) {
    match e {
        Entry::Opt(o) => {
            if s.opts[o].env.is_some() {
                step(s, e, CONFIRM);
                return;
            }
            let to = pick(i);
            if shown_pick(s, o) != to {
                set_value(s, o, to);
            }
        }
        Entry::Swz(item) => {
            if swizz::get(item.key) != i {
                swizz::set(item.key, i);
            }
        }
        Entry::Sys(row) => share_choose(s, row, i),
    }
}

/// The value option `o` shows: one waiting to settle, else the file's.
fn shown_pick(s: &State, o: usize) -> Pick {
    match s.menu.pending {
        Some((p, to, _)) if p == o => to,
        _ => s.opts[o].wanted,
    }
}

/// Option `o` to `to`: at once, or once the presses stop when its change
/// resets the title's frame ([`SETTLE`]).
fn set_value(s: &mut State, o: usize, to: Pick) {
    if s.menu.pending.is_some_and(|(p, _, _)| p != o) {
        flush(s);
    }
    if s.opts[o].when(s.live) == When::Reset {
        s.menu.pending = Some((o, to, Instant::now() + SETTLE));
    } else {
        s.menu.pending = None;
        change(s, o, to);
    }
}

/// The Share page's actions: Up/Down between its rows, Left/Right the profile picked, A runs
/// one, X stars it.
fn act_on_share(s: &mut State, act: u32) {
    let at = s.menu.cursor[SHARE].min(SHARE_ROWS.len() - 1);
    s.menu.note = None;
    if act & (UP | DOWN) != 0 {
        let n = SHARE_ROWS.len();
        s.menu.cursor[SHARE] = if act & UP != 0 { (at + n - 1) % n } else { (at + 1) % n };
    } else if act & PREV_PAGE != 0 {
        turn_page(s, -1);
    } else if act & NEXT_PAGE != 0 {
        turn_page(s, 1);
    } else if act & FAVOURITE != 0 {
        toggle_favourite(s, Entry::Sys(at));
    } else if act & BACK != 0 {
        close(s);
    } else {
        share_act(s, at, act);
    }
}

/// (swizz) Left, Right or A on System row `row` (on its page, in Favorites or a search).
fn share_act(s: &mut State, row: usize, act: u32) {
    use std::sync::atomic::Ordering::Relaxed;
    if act & (LEFT | RIGHT) != 0 && (row == 2 || row == 3) {
        let (cell, n) = if row == 2 { (&SAVE_PICK, save_choices(s).len()) } else { (&LOAD_PICK, load_choices(s).len()) };
        let cur = cell.load(Relaxed).min(n - 1);
        cell.store(if act & LEFT != 0 { (cur + n - 1) % n } else { (cur + 1) % n }, Relaxed);
        return;
    }
    if act & CONFIRM == 0 {
        return;
    }
    let note = match row {
        0 => export(s),
        1 => import(s),
        2 => match picked(&save_choices(s), &SAVE_PICK).1 {
            Choice::Profile(name) => save_profile(s, &name),
            _ => {
                s.menu.naming = Some(String::new());
                s.menu.typed = typing_keys();
                "Type a name for the new profile, then Enter to save it (Esc: not saved).".to_owned()
            }
        },
        3 => load_profile(s),
        4 => restart(),
        _ => quit(),
    };
    println!("settings       share: {note}");
    s.menu.note = Some(note);
}

/// (swizz) Bubble `i` of System row `row` clicked: a profile picked, or `<` / `>` stepping
/// through them; one clicked again (it was picked already) saved or loaded.
fn share_choose(s: &mut State, row: usize, i: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    if row != 2 && row != 3 {
        return share_act(s, row, CONFIRM);
    }
    let (list, cell) = if row == 2 { (save_choices(s), &SAVE_PICK) } else { (load_choices(s), &LOAD_PICK) };
    let (at, _) = picked(&list, cell);
    let (_, _, does) = chips_for(&list, at);
    match does.get(i) {
        Some(Err(by)) => {
            let n = list.len() as isize;
            cell.store(((at as isize + by) % n + n) as usize % list.len(), Relaxed);
        }
        Some(Ok(to)) if *to == at => share_act(s, row, CONFIRM),
        Some(Ok(to)) => {
            cell.store(*to, Relaxed);
            let verb = if row == 3 { "load it" } else if *to == 0 { "name a new profile" } else { "save over it" };
            s.menu.note = Some(format!("{} picked: click it again, or press Enter, to {verb}.", list[*to].text()));
        }
        None => {}
    }
}

/// (swizz) System row `row` as drawn (its star is the caller's).
fn share_item(s: &State, row: usize) -> SheetItem {
    let (label, _) = SHARE_ROWS[row];
    let control = match row {
        2 | 3 => {
            let (list, cell) = if row == 2 { (save_choices(s), &SAVE_PICK) } else { (load_choices(s), &LOAD_PICK) };
            let (at, _) = picked(&list, cell);
            let (choices, at, _) = chips_for(&list, at);
            Control::Chips { choices, at: Some(at) }
        }
        _ => Control::Run(label.split(' ').next().unwrap_or(label).to_owned()),
    };
    SheetItem { label: name(label), status: Status::Plain, control, favourite: None }
}

/// (swizz) The name being typed for a new profile: keys newly pressed typed into it (Shift for
/// capitals); Enter saves it, Esc gives it up. True if anything changed.
fn type_name(s: &mut State, act: u32) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    if act & BACK != 0 {
        s.menu.naming = None;
        s.menu.note = Some("Not saved.".to_owned());
        return true;
    }
    if act & CONFIRM != 0 {
        let name = s.menu.naming.take().unwrap_or_default();
        let note = save_profile(s, &name);
        // The new profile picked, for Load as well.
        let clean = clean_name(&name);
        if let Some(i) = save_choices(s).iter().position(|c| *c == Choice::Profile(clean.clone())) {
            SAVE_PICK.store(i, std::sync::atomic::Ordering::Relaxed);
        }
        if let Some(i) = load_choices(s).iter().position(|c| *c == Choice::Profile(clean.clone())) {
            LOAD_PICK.store(i, std::sync::atomic::Ordering::Relaxed);
        }
        println!("settings       share: {note}");
        s.menu.note = Some(note);
        return true;
    }
    let now = typing_keys();
    let mut was = std::mem::replace(&mut s.menu.typed, now.clone());
    was.resize(256, false);
    // SAFETY: a plain Win32 query.
    let shift = unsafe { GetAsyncKeyState(0x10) } < 0;
    let Some(name) = s.menu.naming.as_mut() else { return false };
    let mut changed = false;
    for vk in 0..256usize {
        if !now[vk] || was[vk] {
            continue;
        }
        match vk {
            0x08 => {
                name.pop();
            }
            0x2E => name.clear(),
            0x20 => name.push(' '),
            0xBD | 0x6D => name.push(if shift { '_' } else { '-' }),
            v if (0x30..=0x39).contains(&v) => name.push(v as u8 as char),
            v if (0x41..=0x5A).contains(&v) => name.push(if shift { v as u8 as char } else { (v as u8 as char).to_ascii_lowercase() }),
            _ => continue,
        }
        changed = true;
    }
    name.truncate(NAME_MAX);
    changed
}

/// Quit game: armed by the first press; the second within four seconds ends the game at once
/// ([`end_now`]).
fn quit() -> String {
    let mut armed = QUIT_ARMED.lock().unwrap_or_else(|e| e.into_inner());
    if !armed.is_some_and(|at| at.elapsed() < Duration::from_secs(4)) {
        *armed = Some(Instant::now());
        return "Press Quit game again within four seconds to close the game.".to_owned();
    }
    *armed = None;
    tracing::info!("settings menu: Quit game");
    end_now();
    "Closing the game...".to_owned()
}

/// (swizz) Ends the game now, as it ends itself (`crate::modules::lifecycle`): its window hidden
/// at once, then the run's summary, the pad released and the compiled pipelines kept for the
/// next run, and the process ended. Before, Quit closed the title's window and ended the
/// process eight seconds later: the window came back first and the game closed after a while.
fn end_now() {
    use windows_sys::Win32::UI::WindowsAndMessaging as wm;
    // SAFETY: a window of this process, hidden.
    unsafe {
        let hwnd = wm::GetForegroundWindow();
        let mut pid = 0;
        wm::GetWindowThreadProcessId(hwnd, &mut pid);
        if !hwnd.is_null() && pid == std::process::id() {
            wm::ShowWindow(hwnd, wm::SW_HIDE);
        }
    }
    std::thread::spawn(|| crate::modules::lifecycle::end_now());
}

/// The options and the bindings to the share file beside settings.ini.
fn export(s: &State) -> String {
    let settings: Vec<(&str, String)> = s
        .opts
        .iter()
        .filter(|o| !o.def.at_launch())
        .map(|o| (o.def.key, o.wanted.map_or_else(|| "default".to_owned(), |i| o.def.choices[i].text.to_owned())))
        .collect();
    let bindings = crate::modules::gameinput::mnk::bindings_path().and_then(|p| std::fs::read_to_string(p).ok());
    let path = share::path_beside(&s.path);
    match save(&path, &share::render(&settings, bindings.as_deref())) {
        Ok(()) => format!(
            "Exported {} options{} to {}.",
            settings.iter().filter(|(k, _)| !share::excluded(k)).count(),
            if bindings.is_some() { " and your keys" } else { "" },
            path.display()
        ),
        Err(e) => format!("Not exported: {} ({e}).", path.display()),
    }
}

/// The share file beside settings.ini into the options (as the menu sets
/// them) and bindings.ini (read at the next start).
fn import(s: &mut State) -> String {
    let path = share::path_beside(&s.path);
    let shared = match share::read(&path).and_then(|t| share::parse(&t)) {
        Ok(shared) => shared,
        Err(e) => return format!("Not imported: {e}."),
    };
    let (mut set, mut skipped) = (0, 0);
    for (key, value) in &shared.settings {
        let found = s.opts.iter().position(|o| o.def.key.eq_ignore_ascii_case(key) && !o.def.at_launch());
        let pick = found.filter(|&o| !share::excluded(key) && s.opts[o].env.is_none()).and_then(|o| super::parse(s.opts[o].def, value).map(|p| (o, p)));
        match pick {
            Some((o, p)) => {
                if s.opts[o].wanted != p {
                    change(s, o, p);
                    set += 1;
                }
            }
            None => skipped += 1,
        }
    }
    let keys = if shared.bindings.is_empty() {
        String::new()
    } else {
        use crate::modules::gameinput::mnk;
        match mnk::bindings_path() {
            None => " Keys not taken: mouse and keyboard is off.".to_owned(),
            Some(p) => {
                let merged = share::merge_bindings(mnk::DEFAULT_BINDINGS, &shared.bindings);
                match mnk::check_bindings(&merged) {
                    Err(e) => format!(" Keys not taken: larp would not read them ({e})."),
                    Ok(()) => {
                        let _ = std::fs::copy(&p, p.with_extension("ini.before-import"));
                        match save(&p, &merged) {
                            Ok(()) => " Keys written: they take effect at the next start.".to_owned(),
                            Err(e) => format!(" Keys not written ({e})."),
                        }
                    }
                }
            }
        }
    };
    format!("Imported: {set} options changed, {skipped} skipped.{keys}")
}

/// The file's value of option `o` becomes `to`: written to the file at
/// once, and given to the title at once or at the next start.
fn change(s: &mut State, o: usize, to: Pick) {
    let opt = &mut s.opts[o];
    if opt.wanted == to {
        return;
    }
    let (was, def) = (opt.text(opt.wanted), opt.def);
    opt.wanted = to;
    let text = to.map_or("default", |i| def.choices[i].text);
    s.file.set(def.key, text, def.page);
    let saved = match save(&s.path, &s.file.text()) {
        Ok(()) => format!("written to {}", s.path.display()),
        Err(e) => format!("not written to {} ({e})", s.path.display()),
    };
    let opt = &mut s.opts[o];
    let when = match opt.when(s.live) {
        w @ (When::Now | When::Reset) if !def.target.in_block() => {
            opt.running = to;
            super::ours(def.target, to.map(|i| def.choices[i].value));
            if w == When::Now { "at once, by the layer" } else { "at the title's frame reset, which the layer asks for" }
                .to_owned()
        }
        w @ (When::Now | When::Reset) => {
            opt.queued = Some(to);
            QUEUED.store(true, std::sync::atomic::Ordering::Release);
            if w == When::Now { "at once" } else { "at once, by the title's frame reset" }.to_owned()
        }
        When::Start(why) => format!("at the next start ({why})"),
    };
    println!(
        "settings       menu: {} {} -> {}, {when}; {saved}",
        def.key,
        was,
        opt.text(to)
    );
}

/// A value's number, where it reads as one ("+0.5", "60", "75%").
fn number(text: &str) -> Option<f64> {
    text.trim().trim_start_matches('+').trim_end_matches('%').parse().ok()
}

/// Choices shown as a switch: off and on.
fn is_switch(choices: &[larp_game::settings::Choice]) -> bool {
    choices.len() == 2 && choices[0].text == "off" && choices[1].text == "on"
}

/// Choices shown as a slider: five or more numbers rising ("off" may
/// stand first).
fn is_slider(choices: &[larp_game::settings::Choice]) -> bool {
    let rest = if choices.first().is_some_and(|c| c.text == "off") { &choices[1..] } else { choices };
    let numbers: Vec<f64> = rest.iter().filter_map(|c| number(c.text)).collect();
    numbers.len() == rest.len() && choices.len() >= 5 && numbers.windows(2).all(|w| w[0] < w[1])
}

/// When an option's change takes effect, as the colour of its name. The
/// layer's own options that the title reads once say so in their names.
fn status_of(label: &str, when: When) -> Status {
    match when {
        _ if label.contains("(next start)") => Status::Restart,
        When::Now => Status::Live,
        When::Reset => Status::Resets,
        When::Start(_) => Status::Restart,
    }
}

/// A name for a row: in capitals, without what its colour says.
fn name(label: &str) -> String {
    label.replace(" (next start)", "").to_uppercase()
}

/// Row `e` as the sheet draws it.
fn item_of(s: &mut State, e: Entry) -> SheetItem {
    let favourite = Some(is_favourite(s, e));
    match e {
        Entry::Opt(o) => {
            let opt = &s.opts[o];
            if let Some((text, _)) = &opt.env {
                return SheetItem { label: name(opt.def.label), status: Status::Fixed, control: Control::Text(text.clone(), Tone::Fixed), favourite };
            }
            let shown = shown_pick(s, o);
            let choices = opt.def.choices;
            let control = if is_switch(choices) && let Some(i) = shown {
                Control::Switch(i == 1)
            } else if is_slider(choices) {
                let at = shown.map(|i| i as f32 / (choices.len() - 1).max(1) as f32);
                // The default's bubble with the number it stands for ("title (1)": "default 1").
                let title = opt.text(None);
                let number = title.split_once('(').and_then(|(_, r)| r.strip_suffix(')')).map(str::trim);
                let default = Some(number.map_or_else(|| "default".to_owned(), |n| format!("default {n}")));
                Control::Slider { at, text: shown.map(|_| opt.text(shown)).unwrap_or_default(), default }
            } else {
                let mut bubbles = vec!["default".to_owned()];
                bubbles.extend(choices.iter().map(|c| c.text.to_owned()));
                Control::Chips { choices: bubbles, at: Some(index(shown)) }
            };
            SheetItem { label: name(opt.def.label), status: status_of(opt.def.label, opt.when(s.live)), control, favourite }
        }
        Entry::Swz(item) => {
            let value = swizz::get(item.key);
            let (control, status) = match item.kind {
                Kind::Action => (Control::Run("Run".to_owned()), Status::Plain),
                Kind::Toggle => (Control::Switch(value == 1), Status::Live),
                Kind::List(c) => (Control::Chips { choices: c.iter().map(|t| (*t).to_owned()).collect(), at: Some(value) }, Status::Live),
            };
            let next_start = item.key.starts_with("no_") || item.key == "rain_beads";
            let status = if next_start && status == Status::Live { Status::Restart } else { status };
            SheetItem { label: name(item.label), status, control, favourite }
        }
        Entry::Sys(row) => SheetItem { favourite, ..share_item(s, row) },
    }
}

/// The hints along the bottom: the pad's buttons, the keys, what they do.
fn hints(change: &str) -> Vec<(Button, String, String)> {
    vec![
        (Button::A, "Enter".to_owned(), change.to_owned()),
        (Button::B, "Esc".to_owned(), "Close".to_owned()),
        (Button::X, "F".to_owned(), "Favorite".to_owned()),
        (Button::Shoulders, "Tab".to_owned(), "Tabs".to_owned()),
    ]
}

/// The sheet with the parts every page has, shown from the next present.
#[allow(clippy::too_many_arguments)]
fn present(
    s: &State,
    info: &str,
    items: Vec<SheetItem>,
    selected: Option<usize>,
    scroll: (usize, usize),
    help: (&str, String),
    note: String,
    hints: Vec<(Button, String, String)>,
) {
    let pages = order();
    let tab = pages.iter().position(|&p| p == s.menu.page).unwrap_or(0);
    let total = scroll.1;
    let at = selected.map_or(0, |n| scroll.0 + n + 1);
    overlay::show_sheet(Sheet {
        caption: "LARP SWIZZ SETTINGS".to_owned(),
        title: page_name(s.menu.page).to_owned(),
        info: info.to_owned(),
        info_right: if total > 0 { format!("{at} / {total}") } else { String::new() },
        search: s.menu.naming.as_ref().map(|n| format!("Name: {n}")).or_else(|| s.menu.query.clone()),
        tabs: pages.iter().map(|&p| page_name(p).to_owned()).collect(),
        tab: if s.menu.page == SEARCH { usize::MAX } else { tab },
        items,
        selected,
        editing: s.menu.capture.is_some(),
        scroll,
        help_title: help.0.to_owned(),
        help: help.1,
        note,
        hints,
    });
}

/// The Share page's panel.
fn show_share(s: &mut State) {
    let at = s.menu.cursor[SHARE].min(SHARE_ROWS.len() - 1);
    let file = share::path_beside(&s.path);
    let items = (0..SHARE_ROWS.len())
        .map(|row| {
            let favourite = Some(is_favourite(s, Entry::Sys(row)));
            SheetItem { favourite, ..share_item(s, row) }
        })
        .collect();
    let hint = hints("Run");
    let save_to = picked(&save_choices(s), &SAVE_PICK).1;
    let load_from = picked(&load_choices(s), &LOAD_PICK).1;
    present(
        s,
        "Settings to share as one file (the launcher's Export and Import read it too), profiles, and restarting or quitting the game.",
        items,
        Some(at),
        (0, SHARE_ROWS.len()),
        (
            SHARE_ROWS[at].0,
            match at {
                0 | 1 => format!("{} File: {}", SHARE_ROWS[at].1, file.display()),
                2 if let Choice::Profile(n) = &save_to => format!("{} File: {}", SHARE_ROWS[at].1, profile_path(s, n).display()),
                3 if let Choice::Profile(n) = &load_from => format!("{} File: {}", SHARE_ROWS[at].1, profile_path(s, n).display()),
                2 | 3 => format!("{} Folder: {}", SHARE_ROWS[at].1, profiles_dir(s).display()),
                _ => SHARE_ROWS[at].1.to_owned(),
            },
        ),
        s.menu.note.clone().unwrap_or_default(),
        hint,
    );
}

/// Redraws the menu if it is open (from `crate::settings::refresh`).
pub(super) fn refresh(s: &mut State) {
    if s.menu.open {
        show(s);
    }
}

fn show(s: &mut State) {
    let page = s.menu.page;
    if page == SHARE {
        show_share(s);
        return;
    }
    if page == CONTROLS {
        controls_page::show(s);
        return;
    }
    let list = entries(s, page);
    let n = list.len();
    keep_in_view(s, page, n);
    let (at, top) = (s.menu.cursor[page], s.menu.top[page]);
    let about = match page {
        FAVOURITES => "Your favorite settings. X, F or a row's star adds or takes one out.",
        SEARCH => "Type to find a setting on any page. Esc leaves the search.",
        p if p >= SWIZZ => SWIZZ_PAGES[p - SWIZZ].about,
        p => match PAGES[p] {
            Page::Picture => "Read in the title's code.",
            Page::Untested => "Read by the title; their effect on this host is not known.",
        },
    };
    let items: Vec<SheetItem> = list.iter().skip(top).take(VISIBLE).map(|&e| item_of(s, e)).collect();
    let selected = list.get(at).copied();
    let help = match selected {
        Some(Entry::Opt(o)) => (s.opts[o].def.label, s.opts[o].def.about.to_owned()),
        Some(Entry::Swz(i)) => (i.label, i.about.to_owned()),
        Some(Entry::Sys(i)) => (SHARE_ROWS[i].0, SHARE_ROWS[i].1.to_owned()),
        None => ("", "Nothing here yet: a row's star on any page adds it.".to_owned()),
    };
    let mut note = match selected {
        Some(Entry::Opt(o)) if s.opts[o].env.is_none() => {
            let o = &s.opts[o];
            let when = o.when(s.live);
            if o.wanted != o.running && !matches!(when, When::Now | When::Reset) {
                format!("This run: {}. {}", o.text(o.running), file::when(when))
            } else {
                super::ours_status(o.def.target)
            }
        }
        Some(Entry::Opt(o)) => format!("Fixed by {} in the environment.", s.opts[o].def.env.unwrap_or("a variable")),
        Some(Entry::Swz(_)) => {
            if crate::swizz::natives::ready() {
                swizz::note().unwrap_or_default()
            } else {
                "The game's natives are not bound this run: Larp Swizz's items change nothing (see play.log).".to_owned()
            }
        }
        Some(Entry::Sys(_)) | None => String::new(),
    };
    if s.manager.is_none() && matches!(selected, Some(Entry::Opt(o)) if s.opts[o].def.target.in_block()) {
        note = "No hooks for this build: the title's settings are not changed.".to_owned();
    }
    let change = if matches!(selected, Some(Entry::Swz(i)) if matches!(i.kind, Kind::Action)) || matches!(selected, Some(Entry::Sys(_))) {
        "Run"
    } else {
        "Change"
    };
    let mut hint = hints(change);
    if page == SEARCH {
        hint = vec![
            (Button::A, "Enter".to_owned(), change.to_owned()),
            (Button::B, "Esc".to_owned(), "Leave search".to_owned()),
            (Button::Keys, "Bksp Del".to_owned(), "Erase, clear".to_owned()),
        ];
        if n == 0 {
            note = "Nothing has that in its name. Try fewer letters.".to_owned();
        }
    }
    present(s, about, items, (n > 0).then(|| at - top), (top, n), help, s.menu.note.clone().unwrap_or(note), hint);
}

#[cfg(test)]
mod preset_tests {
    use super::{Kind, PRESETS, SWIZZ_PAGES, SWIZZ_PAGE_VALUES};

    /// The Swizz preset's page choices are items with that many choices.
    #[test]
    fn swizz_page_values_name_real_choices() {
        for &(key, at) in SWIZZ_PAGE_VALUES {
            let item = SWIZZ_PAGES.iter().flat_map(|p| p.items.iter()).find(|i| i.key == key).expect(key);
            match &item.kind {
                Kind::List(c) => assert!(at < c.len(), "{key}"),
                Kind::Toggle => assert!(at < 2, "{key}"),
                _ => panic!("{key} is not a choice"),
            }
        }
    }

    /// Every preset's keys are the menu's options and every value is one the option takes.
    #[test]
    fn every_preset_value_is_an_options_value() {
        for (name, values) in PRESETS {
            for (key, value) in values {
                let def = larp_game::settings::SETTINGS
                    .iter()
                    .find(|d| d.key.eq_ignore_ascii_case(key))
                    .unwrap_or_else(|| panic!("{name}: {key} is no option"));
                assert!(super::super::parse(def, value).is_some(), "{name}: {key} = {value} is not a value of it");
            }
        }
    }
}
