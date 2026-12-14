#![allow(dead_code)]
//! (Ported from larp-frontier RC12.6 `presentsync.rs`, GPL-3.0-or-later, without its F10 rows.)
//!
//! Presentation after Special K (Kaldaien and its contributors, GPL-3.0; SK_26_10_10: `framerate.cpp`'s
//! Latent Sync and its scanline lock, `render/dxgi/dxgi.cpp`'s drop late frames and waitable swap chain):
//!
//! * V-Sync: the present interval, 0 (off) to 4 (a quarter of the refresh) (`LARP_VSYNC`);
//! * drop late frames: with V-Sync every refresh and a frame cap, a present at interval 0 without the
//!   tearing flag, so the screen shows the newest frame at its next refresh and none queues up (or
//!   `DXGI_PRESENT_RESTART` where the swap chain cannot tear) (`LARP_DROP_LATE`, on unless 0);
//! * the waitable swap chain: its frame latency held to 1 to 3 frames, the game's frame waiting for it
//!   before it starts (`LARP_MAX_FRAME_LATENCY`);
//! * present statistics for F9: presents queued and refreshes a present took;
//! * Latent Sync: no V-Sync, yet no tear on screen: each present is timed to the vertical blank, found
//!   by reading the scanline (`D3DKMTGetScanLine`), the tear line moved by `LARP_LATENT_SYNC_OFFSET`
//!   scanlines (`LARP_LATENT_SYNC=1`).

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, Once, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Graphics::Dxgi::{
    DXGI_FRAME_STATISTICS, DXGI_PRESENT, DXGI_PRESENT_ALLOW_TEARING, DXGI_PRESENT_RESTART, DXGI_SWAP_CHAIN_FLAG,
    DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT, IDXGISwapChain2, IDXGISwapChain3,
};
use windows::core::Interface;

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_ascii_lowercase()).filter(|v| !v.is_empty())
}

// F10's live values (`ask`, after Special K's control panel), over the launcher's (the environment).
const UNSET: i32 = i32::MIN;
static LIVE_SYNC: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(UNSET);
static LIVE_DROP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(UNSET);
static LIVE_OFFSET: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(UNSET);

/// F10: `field` 0 V-Sync (0 off, 1 on, 2 to 4 a fraction of the refresh, 5 Latent Sync), 1 drop late
/// frames (0 or 1), 2 Latent Sync's tear line (scanlines); `None` goes back to the launcher's value.
pub fn ask(field: u8, value: Option<f64>) {
    let v = value.filter(|v| v.is_finite()).map_or(UNSET, |v| v.round() as i32);
    match field {
        0 => LIVE_SYNC.store(v, Relaxed),
        1 => LIVE_DROP.store(v, Relaxed),
        2 => LIVE_OFFSET.store(v, Relaxed),
        _ => return,
    }
    tracing::info!(field, value = v, "presentation: changed in F10 ({})", mode());
}

/// F10's status line for the presentation rows.
pub fn status() -> String {
    rows().into_iter().map(|(l, v)| format!("{l}: {v}")).collect::<Vec<_>>().join("  |  ")
}

/// V-Sync as asked: 0 off, 1 to 4, or 5 Latent Sync (F10's, else the launcher's).
fn sync_asked() -> i32 {
    let live = LIVE_SYNC.load(Relaxed);
    if live != UNSET {
        return live.clamp(0, 5);
    }
    static ENV: OnceLock<i32> = OnceLock::new();
    *ENV.get_or_init(|| if var("LARP_LATENT_SYNC").as_deref() == Some("1") { 5 } else { env_interval() as i32 })
}

/// V-Sync: 0 off, 1 every refresh, 2 to 4 a half, a third or a quarter of it.
pub(crate) fn interval() -> u32 {
    match sync_asked() {
        n @ 1..=4 => n as u32,
        _ => 0,
    }
}

/// The launcher's V-Sync (`LARP_VSYNC`).
fn env_interval() -> u32 {
    static I: OnceLock<u32> = OnceLock::new();
    *I.get_or_init(|| {
        let i = match var("LARP_VSYNC").as_deref() {
            Some("1" | "on") => 1,
            Some("2" | "half") => 2,
            Some("3" | "third") => 3,
            Some("4" | "quarter") => 4,
            _ => 0,
        };
        if i > 0 {
            tracing::info!(interval = i, "V-Sync (LARP_VSYNC): each present waits for the refresh (1: every one; 2 to 4: a half to a quarter of the rate)");
        }
        i
    })
}

/// Latent Sync (`LARP_LATENT_SYNC=1`, or F10).
pub(crate) fn latent() -> bool {
    let on = sync_asked() == 5;
    static SAID: Once = Once::new();
    if on {
        SAID.call_once(|| {
            tracing::info!(
                offset = latent_offset(),
                "Latent Sync (LARP_LATENT_SYNC, after Special K): presents without V-Sync, each timed to the vertical blank so the tear stays off the screen; one a refresh"
            );
        });
    }
    on
}

/// Scanlines the tear line is moved by, from the middle of the vertical blank (`LARP_LATENT_SYNC_OFFSET`).
fn latent_offset() -> i32 {
    let live = LIVE_OFFSET.load(Relaxed);
    if live != UNSET {
        return live.clamp(-4000, 4000);
    }
    static O: OnceLock<i32> = OnceLock::new();
    *O.get_or_init(|| var("LARP_LATENT_SYNC_OFFSET").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0).clamp(-4000, 4000))
}

/// Drop late frames (Special K's, on unless `LARP_DROP_LATE=0`): with V-Sync every refresh and a frame cap.
fn drop_late() -> bool {
    let asked = match LIVE_DROP.load(Relaxed) {
        UNSET => !matches!(var("LARP_DROP_LATE").as_deref(), Some("0" | "off")),
        v => v != 0,
    };
    // (The title caps its own frame rate here.)
    let on = asked && interval() == 1;
    static SAID: Once = Once::new();
    if on {
        SAID.call_once(|| tracing::info!("drop late frames (LARP_DROP_LATE): V-Sync's presents queue none; the screen shows the newest frame at its next refresh"));
    }
    on
}

/// The present's interval and flags, for a swap chain that can tear (`tearing`) or not.
pub(crate) fn present_args(tearing: bool) -> (u32, DXGI_PRESENT) {
    match interval() {
        0 => (0, if tearing { DXGI_PRESENT_ALLOW_TEARING } else { DXGI_PRESENT(0) }),
        // Interval 0 without the tearing flag: the compositor shows the newest frame at the next refresh.
        1 if drop_late() => {
            if tearing {
                (0, DXGI_PRESENT(0))
            } else {
                (1, DXGI_PRESENT_RESTART)
            }
        }
        i => (i, DXGI_PRESENT(0)),
    }
}

// ---- the waitable swap chain ----

/// Frames the swap chain may have queued, 1 to 3 (`LARP_MAX_FRAME_LATENCY`; 0: the swap chain as before).
fn max_latency() -> u32 {
    static N: OnceLock<u32> = OnceLock::new();
    *N.get_or_init(|| var("LARP_MAX_FRAME_LATENCY").and_then(|v| v.parse::<u32>().ok()).filter(|n| (1..=3).contains(n)).unwrap_or(0))
}

static WAITABLE: AtomicBool = AtomicBool::new(false);
static WAIT: AtomicIsize = AtomicIsize::new(0);
static WINDOW: AtomicIsize = AtomicIsize::new(0);

/// Before the swap chain is made: whether it is made waitable. Not where another runtime makes or
/// wraps it (Streamline's, AMD's or Intel's frame generation), which may not take the flag.
pub(crate) fn decide_waitable() {
    let asked = max_latency() > 0;
    let others = crate::skodar::loaded();
    WAITABLE.store(asked && !others, Relaxed);
    if asked && others {
        tracing::info!("waitable swap chain (LARP_MAX_FRAME_LATENCY): not with Streamline's, AMD's or Intel's frame generation; the swap chain as before");
    }
}

/// The swap chain's own flag for it (with the tearing flag, `crate::host`).
pub(crate) fn swap_chain_flag() -> DXGI_SWAP_CHAIN_FLAG {
    if WAITABLE.load(Relaxed) { DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT } else { DXGI_SWAP_CHAIN_FLAG(0) }
}

/// After the swap chain is made: its window (Latent Sync's display), and its frame latency.
pub(crate) fn swap_chain_made(swap_chain: &IDXGISwapChain3, hwnd: HWND) {
    WINDOW.store(hwnd.0 as isize, Relaxed);
    if !WAITABLE.load(Relaxed) {
        return;
    }
    let Ok(two) = swap_chain.cast::<IDXGISwapChain2>() else {
        tracing::warn!("waitable swap chain: the swap chain has no IDXGISwapChain2; not waited for");
        return;
    };
    // SAFETY: a live swap chain made with the waitable flag.
    unsafe {
        if two.SetMaximumFrameLatency(max_latency()).is_err() {
            tracing::warn!("waitable swap chain: SetMaximumFrameLatency refused; not waited for");
            return;
        }
        let h = two.GetFrameLatencyWaitableObject();
        if h.is_invalid() || h.0.is_null() {
            return;
        }
        WAIT.store(h.0 as isize, Relaxed);
    }
    tracing::info!(frames = max_latency(), "waitable swap chain (LARP_MAX_FRAME_LATENCY, after Special K): each game frame waits for it before it starts");
}

/// At the start of the game's frame: the wait for the swap chain (at most 100 ms), if it is waitable.
pub fn frame_begin() {
    let h = WAIT.load(Relaxed);
    if h != 0 {
        // SAFETY: the swap chain's waitable object, kept for the run.
        unsafe {
            let _ = windows::Win32::System::Threading::WaitForSingleObjectEx(HANDLE(h as _), 100, true);
        }
    }
}

// ---- present statistics ----

static QUEUED: AtomicU32 = AtomicU32::new(0);
static REFRESHES_X100: AtomicU32 = AtomicU32::new(0);
static STATS: AtomicBool = AtomicBool::new(false);

/// After a present: every eighth, the swap chain's statistics.
pub(crate) fn after_present(swap_chain: &IDXGISwapChain3) {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.load(Relaxed);
    if n % 120 == 0 {
        flip_mode(swap_chain);
    }
    if N.fetch_add(1, Relaxed) % 8 != 0 {
        return;
    }
    let mut s = DXGI_FRAME_STATISTICS::default();
    // SAFETY: a live swap chain and a structure to fill.
    let last = unsafe {
        if swap_chain.GetFrameStatistics(&mut s).is_err() {
            return;
        }
        match swap_chain.GetLastPresentCount() {
            Ok(n) => n,
            Err(_) => return,
        }
    };
    QUEUED.store(last.saturating_sub(s.PresentCount), Relaxed);
    static LAST: Mutex<(u32, u32)> = Mutex::new((0, 0));
    let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let presents = s.PresentCount.wrapping_sub(l.0);
    let refreshes = s.PresentRefreshCount.wrapping_sub(l.1);
    if l.0 != 0 && (1..10_000).contains(&presents) && refreshes < 100_000 {
        REFRESHES_X100.store(refreshes * 100 / presents, Relaxed);
        STATS.store(true, Relaxed);
    }
    *l = (s.PresentCount, s.PresentRefreshCount);
}

/// F9's Presentation rows (label, value), as Special K's present statistics: the sync mode, the swap
/// chain (tearing, frame latency), the refresh (Latent Sync's lock, or the monitor's), and the queue.
/// How the frames reach the screen, as DXGI tells it (`IDXGISwapChainMedia::GetFrameStatisticsMedia`'s
/// presentation mode, asked every 120 presents): -1 not asked yet, -2 not told (no such interface, as on a
/// swap chain another layer wraps), -3 the call failed; else DXGI_FRAME_PRESENTATION_MODE (0 composed by the
/// desktop, 1 an overlay plane, 2 none: the frame flipped straight to the screen, 3 composition failure).
static FLIP: AtomicIsize = AtomicIsize::new(-1);

fn flip_mode(swap_chain: &IDXGISwapChain3) {
    use windows::Win32::Graphics::Dxgi::{DXGI_FRAME_STATISTICS_MEDIA, IDXGISwapChainMedia};
    // Streamline's proxy does not answer; the native swap chain behind it does.
    let media = swap_chain.cast::<IDXGISwapChainMedia>().ok();
    let mode = match media.ok_or(()) {
        Err(()) => -2,
        Ok(media) => {
            let mut s = DXGI_FRAME_STATISTICS_MEDIA::default();
            // SAFETY: a live swap chain and a structure to fill.
            match unsafe { media.GetFrameStatisticsMedia(&mut s) } {
                Ok(()) => s.CompositionMode.0 as isize,
                Err(_) => -3,
            }
        }
    };
    if FLIP.swap(mode, Relaxed) != mode {
        tracing::info!(mode, shown = %flip_words(mode), "swap chain: how the frames reach the screen (DXGI)");
    }
}

fn flip_words(mode: isize) -> String {
    match mode {
        0 => "composed by the desktop (no independent flip)".into(),
        1 => "independent flip, on an overlay plane".into(),
        2 => "independent flip".into(),
        3 => "composition failure".into(),
        -1 => "not asked yet".into(),
        -2 => "not told".into(),
        -3 => "not told (DXGI has no statistics yet)".into(),
        m => format!("mode {m}"),
    }
}

pub(crate) fn rows() -> Vec<(&'static str, String)> {
    let mut rows = vec![("Sync", mode())];
    let tearing = crate::host::tearing_allowed();
    let mut chain = format!("flip discard, {}", if tearing { "tearing allowed" } else { "no tearing" });
    if WAIT.load(Relaxed) != 0 {
        chain += &format!(", waitable ({} frame{})", max_latency(), if max_latency() == 1 { "" } else { "s" });
    }
    if tearing && interval() == 0 && !latent() {
        chain += ", G-Sync/FreeSync can follow";
    }
    rows.push(("Swap chain", chain));
    // (DXGI answers on few swap chains, so a row only where it does; PresentMon is the sure way.)
    if FLIP.load(Relaxed) >= 0 {
        rows.push(("Shown", flip_words(FLIP.load(Relaxed))));
    }
    if latent() && LOCKED.load(Relaxed) {
        let period = PERIOD_NS.load(Relaxed) as f64;
        rows.push(("Refresh", format!("{:.3} Hz locked, {} / {} lines", 1e9 / period, VISIBLE.load(Relaxed), TOTAL.load(Relaxed))));
    }
    // (Not where Streamline's swap chain shows the frames: its statistics are its proxy's, not the screen's;
    // with flip metering the frames are held after the present, so PresentMon is the sure way.)
    if STATS.load(Relaxed) && !crate::skodar::ready() {
        let each = f64::from(REFRESHES_X100.load(Relaxed)) / 100.0;
        rows.push(("Presents", format!("{} queued, {each:.2} refreshes each", QUEUED.load(Relaxed))));
    }
    rows
}

/// The sync mode in words.
fn mode() -> String {
    if latent() {
        return if LOCKED.load(Relaxed) { format!("Latent Sync, tear line {:+}", latent_offset()) } else { "Latent Sync (finding the refresh)".to_owned() };
    }
    match interval() {
        0 => "V-Sync off".to_owned(),
        1 if drop_late() => "V-Sync, drop late frames".to_owned(),
        1 => "V-Sync".to_owned(),
        n => format!("V-Sync 1/{n} of the refresh"),
    }
}

/// F9's line: the mode, and the statistics where the swap chain gives them.
#[allow(dead_code)]
pub(crate) fn summary() -> String {
    let mut s = if latent() {
        if LOCKED.load(Relaxed) { format!("Latent Sync (tear line {:+})", latent_offset()) } else { "Latent Sync (finding the refresh)".to_owned() }
    } else {
        match interval() {
            0 => "V-Sync off".to_owned(),
            1 if drop_late() => "V-Sync, drop late frames".to_owned(),
            1 => "V-Sync".to_owned(),
            n => format!("V-Sync 1/{n}"),
        }
    };
    if WAIT.load(Relaxed) != 0 {
        s += &format!(", latency {}", max_latency());
    }
    if STATS.load(Relaxed) {
        s += &format!(", queued {}, {:.2} refreshes each", QUEUED.load(Relaxed), f64::from(REFRESHES_X100.load(Relaxed)) / 100.0);
    }
    s
}

// ---- Latent Sync ----

#[repr(C)]
struct OpenAdapter {
    device_name: [u16; 32],
    adapter: u32,
    luid_low: u32,
    luid_high: i32,
    source: u32,
}

#[repr(C)]
struct ScanLine {
    adapter: u32,
    source: u32,
    in_vblank: u8,
    scan_line: u32,
}

type ScanFn = unsafe extern "system" fn(*mut ScanLine) -> i32;

struct Kmt {
    scan: ScanFn,
    adapter: u32,
    source: u32,
}

/// The display the game's window is on, opened for reading its scanline.
fn open_display() -> Option<Kmt> {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOEXW, MonitorFromWindow};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    let hwnd = WINDOW.load(Relaxed);
    if hwnd == 0 {
        return None;
    }
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: the game's window, and a structure of the size it says.
    let ok = unsafe { GetMonitorInfoW(MonitorFromWindow(HWND(hwnd as _), MONITOR_DEFAULTTONEAREST), (&raw mut info).cast::<MONITORINFO>()) };
    if !ok.as_bool() {
        return None;
    }
    let name: Vec<u16> = "gdi32.dll\0".encode_utf16().collect();
    // SAFETY: a terminated name; gdi32 stays loaded.
    let gdi = unsafe { LoadLibraryW(name.as_ptr()) };
    if gdi.is_null() {
        return None;
    }
    // SAFETY: a loaded module and terminated names.
    let open = unsafe { GetProcAddress(gdi, c"D3DKMTOpenAdapterFromGdiDisplayName".as_ptr().cast()) }?;
    // SAFETY: as above.
    let scan = unsafe { GetProcAddress(gdi, c"D3DKMTGetScanLine".as_ptr().cast()) }?;
    // SAFETY: the exports are of these signatures.
    let open: unsafe extern "system" fn(*mut OpenAdapter) -> i32 = unsafe { std::mem::transmute(open) };
    // SAFETY: as above.
    let scan: ScanFn = unsafe { std::mem::transmute(scan) };
    let mut a = OpenAdapter { device_name: info.szDevice, adapter: 0, luid_low: 0, luid_high: 0, source: 0 };
    // SAFETY: a structure with the display's name.
    if unsafe { open(&mut a) } != 0 {
        tracing::warn!("Latent Sync: the display could not be opened for its scanline");
        return None;
    }
    Some(Kmt { scan, adapter: a.adapter, source: a.source })
}

fn base() -> Instant {
    static B: OnceLock<Instant> = OnceLock::new();
    *B.get_or_init(Instant::now)
}

/// When a refresh's scanline 0 was (ns after [`base`]), the refresh period (ns), and the visible and total scanlines.
static T0_NS: AtomicU64 = AtomicU64::new(0);
static PERIOD_NS: AtomicU64 = AtomicU64::new(0);
static VISIBLE: AtomicU32 = AtomicU32::new(0);
static TOTAL: AtomicU32 = AtomicU32::new(0);
static LOCKED: AtomicBool = AtomicBool::new(false);

/// Reads the scanline until it has wrapped six times: the refresh's period and phase.
fn measure(k: &Kmt) -> Option<(u64, u64, u32, u32)> {
    let b = base();
    let start = Instant::now();
    let (mut prev, mut visible, mut top) = (None::<u32>, 0u32, 0u32);
    let mut wraps: Vec<(u64, u32)> = Vec::new();
    while start.elapsed() < Duration::from_millis(400) && wraps.len() < 9 {
        let mut s = ScanLine { adapter: k.adapter, source: k.source, in_vblank: 0, scan_line: 0 };
        // SAFETY: the opened display's adapter and source.
        if unsafe { (k.scan)(&mut s) } != 0 {
            return None;
        }
        let now = b.elapsed().as_nanos() as u64;
        if s.in_vblank == 0 {
            visible = visible.max(s.scan_line);
        }
        top = top.max(s.scan_line);
        // A wrap is the scanline back near the top from far down the screen (a read that
        // merely jitters backwards, or one in the blank, is none).
        if let Some(p) = prev
            && p > 512
            && s.scan_line.saturating_mul(4) < p
        {
            wraps.push((now, s.scan_line));
        }
        prev = Some(s.scan_line);
    }
    if wraps.len() < 5 || top < 100 {
        return None;
    }
    let last = wraps[wraps.len() - 1];
    // The median of the wraps' intervals: one missed or doubled read does not move it.
    let mut gaps: Vec<u64> = wraps.windows(2).map(|w| w[1].0 - w[0].0).collect();
    gaps.sort_unstable();
    let period = gaps[gaps.len() / 2];
    if !(2_000_000..=50_000_000).contains(&period) {
        return None;
    }
    let total = top + 1;
    let line_ns = period / u64::from(total);
    Some((last.0.saturating_sub(u64::from(last.1) * line_ns), period, visible + 1, total))
}

/// The thread that keeps the lock: measured again every two seconds (the refresh drifts against the clock).
fn start_lock() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new().name("larp latent sync".into()).spawn(|| {
            let mut kmt = None;
            let mut said = false;
            loop {
                if kmt.is_none() {
                    kmt = open_display();
                }
                if let Some(k) = &kmt {
                    match measure(k) {
                        Some((t0, period, visible, total)) => {
                            T0_NS.store(t0, Relaxed);
                            PERIOD_NS.store(period, Relaxed);
                            VISIBLE.store(visible, Relaxed);
                            TOTAL.store(total, Relaxed);
                            if !LOCKED.swap(true, Relaxed) || !said {
                                said = true;
                                tracing::info!(
                                    refresh_hz = format_args!("{:.3}", 1e9 / period as f64),
                                    visible,
                                    total,
                                    "Latent Sync: locked to the refresh (scanlines visible / total)"
                                );
                            }
                        }
                        None => kmt = None,
                    }
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    });
}

/// Before a present with Latent Sync: waits until the next refresh's moment for it, so the flip lands in
/// the vertical blank (one present a refresh). Until the lock is found, no wait.
pub(crate) fn latent_wait() {
    start_lock();
    if !LOCKED.load(Relaxed) {
        return;
    }
    let period = PERIOD_NS.load(Relaxed) as f64;
    let total = f64::from(TOTAL.load(Relaxed).max(1));
    let visible = f64::from(VISIBLE.load(Relaxed));
    let line_ns = period / total;
    // The middle of the vertical blank, and the player's offset.
    let phase = ((visible + total) / 2.0 + f64::from(latent_offset())) * line_ns;
    let b = base();
    let now = b.elapsed().as_nanos() as f64;
    let t0 = T0_NS.load(Relaxed) as f64 + phase;
    // A third of a millisecond for the present call itself.
    let k = ((now + 330_000.0 - t0) / period).ceil();
    let mut due = t0 + k * period;
    static LAST: AtomicU64 = AtomicU64::new(0);
    let last = LAST.load(Relaxed) as f64;
    if last > 0.0 && due < last + period * 0.5 {
        due += period;
    }
    LAST.store(due as u64, Relaxed);
    let target = b + Duration::from_nanos(due.max(0.0) as u64);
    let coarse = Duration::from_micros(1500);
    let now = Instant::now();
    if target > now + coarse {
        std::thread::sleep(target - now - coarse);
    }
    while Instant::now() < target {
        std::hint::spin_loop();
    }
}
