//! HDR10 presentation (`LARP_HDR=1`): queries the host display's HDR luminance
//! via `IDXGIOutput6::GetDesc1` for `XDisplayTryEnableHdrMode` and configures
//! the swap chain color space (`DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020`).
//!
//! Ported from Darner (`host/hdr.rs`, GPL-3.0-or-later).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
    DXGI_FORMAT, DXGI_FORMAT_R10G10B10A2_UNORM,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_OUTPUT_DESC1, IDXGIFactory1, IDXGIOutput6, IDXGISwapChain3,
};
use windows::core::Interface;

static HDR_ACTIVE: AtomicBool = AtomicBool::new(false);

/// The choice of the settings file and F10 (`hdr`; `LARP_HDR` wins over it, as the settings
/// give it): 0 none given, 1 off, 2 on. Read once, at the first question; a change after it is
/// kept for the next start (the title asks for its HDR mode once, at its start).
static ASKED: AtomicU8 = AtomicU8::new(0);
/// What [`hdr_enabled`] settled on, once asked: 1 off, 2 on.
static SETTLED: AtomicU8 = AtomicU8::new(0);

/// The settings' choice (F10's HDR row): `None` its default (off).
pub fn ask(on: Option<bool>) {
    ASKED.store(match on { Some(true) => 2, Some(false) => 1, None => 0 }, Ordering::Relaxed);
}

/// Whether HDR10 output was opted in: `LARP_HDR=1`, or the settings' HDR row on.
pub fn hdr_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let env = std::env::var_os("LARP_HDR").or_else(|| std::env::var_os("DARNER_HDR"));
        let on = match env {
            Some(v) => v == "1" || v.eq_ignore_ascii_case("on"),
            None => ASKED.load(Ordering::Relaxed) == 2,
        };
        SETTLED.store(if on { 2 } else { 1 }, Ordering::Relaxed);
        on
    })
}

/// A line for F10's HDR row.
pub fn status() -> String {
    let settled = SETTLED.load(Ordering::Relaxed);
    let asked = ASKED.load(Ordering::Relaxed);
    let now = match settled {
        0 => return String::new(),
        2 if hdr_active() => "HDR10 now".to_string(),
        2 if display_info().is_none() => "on, but Windows HDR is off: SDR now (turn on Use HDR in Windows display settings)".to_string(),
        2 => "on, SDR now (the game's picture is not 10-bit)".to_string(),
        _ => "SDR now".to_string(),
    };
    let wanted = if asked == 2 { 2 } else { 1 };
    if std::env::var_os("LARP_HDR").is_none() && wanted != settled {
        format!("{now}; the change takes effect at the next start")
    } else {
        now
    }
}

/// Whether the swap chain is currently presenting in HDR10 (PQ / BT.2020).
pub fn hdr_active() -> bool {
    HDR_ACTIVE.load(Ordering::Relaxed)
}

/// A number from the environment, if it is one.
fn env_nits(names: &[&str]) -> Option<f32> {
    names.iter().find_map(|n| std::env::var(n).ok()).and_then(|s| s.trim().parse::<f32>().ok()).filter(|v| v.is_finite())
}
/// A switch from the environment (1 / on, 0 / off), if given.
fn env_switch(name: &str) -> Option<bool> {
    std::env::var(name).ok().map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
}

// (swizz) The HDR settings of F10 and the launcher (Picture page). 0 in a nits
// value: none given (the default). The environment wins over each.
/// `hdr_peak`: the screen's peak in nits (0: what Windows reports).
static PEAK: AtomicU32 = AtomicU32::new(0);
/// `hdr_paper_white`: the interface's white in nits (0: 150).
static PAPER: AtomicU32 = AtomicU32::new(0);
/// `hdr_mapping`: 0 none given (off), 1 off, 2 on.
static MAPPING: AtomicU8 = AtomicU8::new(0);
/// `hdr_white_clip`: the scene's brightest kept level in nits (0: 4000).
static CLIP: AtomicU32 = AtomicU32::new(0);
/// `hdr_per_channel`: 0 none given (off), 1 off, 2 on.
static PER_CHANNEL: AtomicU8 = AtomicU8::new(0);
/// What the game was told to tone-map to, and the screen's own peak, once asked
/// ([`display_info`]). The roll-off runs while the first is above the peak asked now.
static SETTLED_MAP: OnceLock<(f32, f32)> = OnceLock::new();

fn nits(v: Option<f32>) -> u32 {
    v.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(0.0).to_bits()
}
fn switch(v: Option<bool>) -> u8 {
    match v { Some(true) => 2, Some(false) => 1, None => 0 }
}
pub fn set_peak(v: Option<f32>) { PEAK.store(nits(v), Ordering::Relaxed) }
pub fn set_paper_white(v: Option<f32>) { PAPER.store(nits(v), Ordering::Relaxed) }
pub fn set_mapping(v: Option<bool>) { MAPPING.store(switch(v), Ordering::Relaxed) }
pub fn set_white_clip(v: Option<f32>) { CLIP.store(nits(v), Ordering::Relaxed) }
pub fn set_per_channel(v: Option<bool>) { PER_CHANNEL.store(switch(v), Ordering::Relaxed) }

/// The asked peak in nits, if one was given (environment first).
fn peak_asked() -> Option<f32> {
    env_nits(&["LARP_HDR_MAX_NITS", "DARNER_HDR_MAX_NITS"])
        .or_else(|| Some(f32::from_bits(PEAK.load(Ordering::Relaxed))).filter(|v| *v > 0.0))
        .map(|n| n.clamp(200.0, 10_000.0))
}
/// Whether the RenoDX-style highlight mapping is asked for.
fn mapping_asked() -> bool {
    env_switch("LARP_HDR_MAPPING").unwrap_or(MAPPING.load(Ordering::Relaxed) == 2)
}
/// The white clip asked for, in nits (4000 when none was).
fn white_clip() -> f32 {
    env_nits(&["LARP_HDR_WHITE_CLIP"])
        .or_else(|| Some(f32::from_bits(CLIP.load(Ordering::Relaxed))).filter(|v| *v > 0.0))
        .unwrap_or(4000.0)
        .clamp(400.0, 10_000.0)
}
/// Whether the mapping rolls each colour channel on its own (live).
pub fn per_channel() -> bool {
    env_switch("LARP_HDR_PER_CHANNEL").unwrap_or(PER_CHANNEL.load(Ordering::Relaxed) == 2)
}
/// The highlight mapping in force: the level the game was told to tone-map to at its start, and
/// the peak asked now (live) to roll it down to, both in nits; `None` when they are the same.
pub fn mapping() -> Option<(f32, f32)> {
    let (told, screen) = *SETTLED_MAP.get()?;
    let to = peak_asked().unwrap_or(screen);
    (told > to + 1.0).then_some((told, to))
}

/// The F10 line for the HDR picture settings.
pub fn mapping_status() -> String {
    let Some([_, max, _]) = display_info() else {
        return "HDR is off this run (or Windows HDR is off): these apply when it is on.".to_owned();
    };
    let ui = paper_white();
    match mapping() {
        Some((from, to)) => format!(
            "Game tone-maps to {from:.0} nits, highlights rolled down to {to:.0} nits {}; HUD at {ui:.0} nits. Peak and per-channel apply at once; mapping and white clip at the next start.",
            if per_channel() { "per channel" } else { "by brightness" }
        ),
        None => format!("Game tone-maps to {max:.0} nits itself; HUD at {ui:.0} nits. A lower peak applies at once (highlights rolled down to it); mapping and white clip changes take effect at the next start."),
    }
}

/// SDR UI paper white brightness in nits on an HDR10 output: `LARP_HDR_PAPER_WHITE`, else F10's
/// HUD paper white (live), 80..=500, default 150.
pub fn paper_white() -> f32 {
    env_nits(&["LARP_HDR_PAPER_WHITE", "DARNER_HDR_PAPER_WHITE"])
        .or_else(|| Some(f32::from_bits(PAPER.load(Ordering::Relaxed))).filter(|v| *v > 0.0))
        .unwrap_or(150.0)
        .clamp(80.0, 500.0)
}

fn output_desc() -> Option<DXGI_OUTPUT_DESC1> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let adapter = factory.EnumAdapters1(0).ok()?;
        let output = adapter.EnumOutputs(0).ok()?;
        let output6: IDXGIOutput6 = output.cast().ok()?;
        output6.GetDesc1().ok()
    }
}

/// Host display HDR luminance `[min, max, max_full_frame]` in nits when
/// `LARP_HDR=1` and the Windows display is in HDR mode.
pub fn display_info() -> Option<[f32; 3]> {
    static INFO: OnceLock<Option<[f32; 3]>> = OnceLock::new();
    *INFO.get_or_init(|| {
        if !hdr_enabled() {
            return None;
        }
        let Some(d) = output_desc() else {
            tracing::warn!("HDR: could not query DXGI output; falling back to SDR");
            return None;
        };
        tracing::info!(
            color_space = d.ColorSpace.0,
            min_nits = d.MinLuminance,
            max_nits = d.MaxLuminance,
            max_full_nits = d.MaxFullFrameLuminance,
            "HDR display output queried via DXGI"
        );
        if d.ColorSpace != DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020 {
            tracing::warn!(
                color_space = d.ColorSpace.0,
                "HDR: Windows display is not in HDR mode; falling back to SDR"
            );
            return None;
        }
        let override_max = peak_asked();
        let min = if d.MinLuminance > 0.0 && d.MinLuminance.is_finite() {
            d.MinLuminance
        } else {
            0.001
        };
        let mut max = if d.MaxLuminance > 100.0 && d.MaxLuminance.is_finite() {
            d.MaxLuminance
        } else {
            1000.0
        };
        let mut max_full = if d.MaxFullFrameLuminance > 100.0 && d.MaxFullFrameLuminance.is_finite() {
            d.MaxFullFrameLuminance
        } else {
            max
        };
        if let Some(m) = override_max {
            max = m;
            max_full = max_full.min(m);
        }
        // (swizz) RenoDX-style: the game tone-maps to the white clip, ours rolls it down to the peak.
        let told = if mapping_asked() { white_clip().max(max) } else { max };
        let screen = if d.MaxLuminance > 100.0 && d.MaxLuminance.is_finite() { d.MaxLuminance } else { 1000.0 };
        let _ = SETTLED_MAP.set((told, screen));
        if told > max {
            tracing::info!(white_clip = told, peak = max, "HDR: highlight mapping on: the game tone-maps to the white clip, the planes pass rolls it down to the peak (BT.2390)");
        }
        Some([min, told, max_full])
    })
}

/// Configures the swap chain color space for HDR10 when `LARP_HDR=1` is active
/// and the back buffer is 10-bit (`DXGI_FORMAT_R10G10B10A2_UNORM`).
pub(crate) fn apply_swap_chain(swap_chain: &IDXGISwapChain3, format: DXGI_FORMAT) {
    let want_hdr = display_info().is_some() && format == DXGI_FORMAT_R10G10B10A2_UNORM;
    let cs = if want_hdr {
        DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020
    } else {
        DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709
    };
    let ok = unsafe { swap_chain.SetColorSpace1(cs) }.is_ok();
    HDR_ACTIVE.store(want_hdr && ok, Ordering::Relaxed);
    if want_hdr {
        if ok {
            tracing::info!("swap chain: HDR10 (DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020) active");
        } else {
            tracing::warn!("swap chain: SetColorSpace1(HDR10) failed; presenting SDR");
        }
    }
}
