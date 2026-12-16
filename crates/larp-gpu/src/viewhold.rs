//! Two switches over the view table's record-key lock (`descriptor::host`
//! `HostHeap::made`, or its stripe with `LARP_VIEW_STRIPES`), off by
//! default. Unset, each hook is one cached load and today's code runs.
//! Nothing here enters the shader-cache key.
//!
//! - `LARP_VIEW_HOLD=report` (measurement only): every hold of the lock at
//!   its four sites (`make_from` for a draw / a title write / a drain,
//!   `unmake_shown`, `apart`) timed with two timestamps, from the moment the
//!   lock is had to the moment the holder lets it go. An INFO line every 5 s
//!   and at exit: holds, holds over 1 / 5 / 20 / 100 ms (by site), the time
//!   held over 1 ms, and the longest hold with its site, thread class,
//!   thread, and the part of it spent making a host texture of the registry
//!   (`crate::texevents::Hosted::texture`, under `make_event_found`) with
//!   that texture's size, levels, format and bytes. Holds under 1 ms get no
//!   detail (a count only, added per thread in steps of 256).
//! - `LARP_TEX_BEFORE_LOCK=report|1`: `report` counts the makings that made
//!   a registry texture under the lock (what `1` moves) and their ms, and
//!   those that waited under the lock for another thread's make of the same
//!   texture. `1`: before a making takes the lock, the record is read (a
//!   hint: read again under the lock as before), and if it names a registry
//!   texture not made yet, that texture is made then, with no lock of ours
//!   held (`HostHeap::make_ahead`). Under the lock the making finds the
//!   texture's `OnceLock` set. Same texture, same maker label (slot), same
//!   heap code; only earlier and outside the lock.
//!   Must be zero with `1`: a texture made ahead that the making then did
//!   not use for another reason than a hold that kept the slot on its old
//!   texture (the drain uses it then) or a freed slot held; a making that
//!   still made a texture under the lock (a race with a record written
//!   between the read and the lock can make one: said apart); a texture
//!   made ahead while this thread held a view lock or the registry; a view
//!   lock taken while this thread held the texture registry (a lock-order
//!   inversion: the order is view lock -> registry).

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};


// ---------------------------------------------------------------- switches

/// `LARP_VIEW_HOLD`: 0 off, 1 `report`, 2 `cpu` (report plus the holding
/// thread's CPU cycles over each hold, `QueryThreadCycleTime` twice a hold)
/// (read once).
#[inline]
fn hold_mode() -> u8 {
    static M: OnceLock<u8> = OnceLock::new();
    *M.get_or_init(|| {
        let v = std::env::var("LARP_VIEW_HOLD").unwrap_or_default();
        let m = match v.trim() {
            "" | "0" | "off" => 0,
            "report" | "1" => 1,
            "cpu" => 2,
            other => {
                tracing::warn!(value = other, "LARP_VIEW_HOLD: report or cpu; anything else is off");
                0
            }
        };
        if m != 0 {
            tracing::info!(
                "LARP_VIEW_HOLD={}: every hold of the view table's record-key lock timed (two timestamps{}); an INFO \
                 line every 5 s and at exit with holds over 1/5/20/100 ms, parts, the view made, and the longest hold's \
                 site, thread and texture make",
                if m == 2 { "cpu" } else { "report" },
                if m == 2 { " and two thread cycle-time reads" } else { "" }
            );
            started();
        }
        m
    })
}

/// `LARP_VIEW_HOLD` set (`report` or `cpu`).
#[inline]
pub(crate) fn hold_on() -> bool {
    hold_mode() != 0
}

/// `LARP_VIEW_OUTSIDE_LOCK`: 0 off, 1 report, 2 verify, 3 on (`1`) (read once).
#[inline]
pub(crate) fn outside_mode() -> u8 {
    static M: OnceLock<u8> = OnceLock::new();
    *M.get_or_init(|| {
        let v = std::env::var("LARP_VIEW_OUTSIDE_LOCK").unwrap_or_default();
        let m = match v.trim() {
            "" | "0" | "off" => 0,
            "report" => 1,
            "verify" => 2,
            "1" | "on" => 3,
            other => {
                tracing::warn!(value = other, "LARP_VIEW_OUTSIDE_LOCK: report, verify or 1; anything else is off");
                0
            }
        };
        if m != 0 {
            tracing::info!(
                "LARP_VIEW_OUTSIDE_LOCK={}: {}; an INFO line every 5 s and at exit",
                ["", "report", "verify", "1"][m as usize],
                if m == 1 {
                    "the resource fetch (host copy, buffer copy, placed texture) of view makings timed under the view \
                     lock (no change)"
                } else {
                    "a view making's resource is fetched (made on first use) before the view lock is taken, with no \
                     lock held; the view is made under the lock as before"
                }
            );
            started();
        }
        m
    })
}

/// `LARP_VIEW_OUTSIDE_LOCK=verify|1`: fetch ahead of the lock.
#[inline]
pub(crate) fn outside_ahead() -> bool {
    outside_mode() >= 2
}

/// `LARP_TEX_BEFORE_LOCK`: 0 off, 1 report, 2 on (`1`) (read once).
#[inline]
pub(crate) fn before_mode() -> u8 {
    static M: OnceLock<u8> = OnceLock::new();
    *M.get_or_init(|| {
        let v = std::env::var("LARP_TEX_BEFORE_LOCK").unwrap_or_default();
        let m = match v.trim() {
            "" | "0" | "off" => 0,
            "report" => 1,
            "1" | "on" => 2,
            other => {
                tracing::warn!(value = other, "LARP_TEX_BEFORE_LOCK: report or 1; anything else is off");
                0
            }
        };
        if m != 0 {
            tracing::info!(
                "LARP_TEX_BEFORE_LOCK={}: {}; an INFO line every 5 s and at exit",
                if m == 2 { "1" } else { "report" },
                if m == 2 {
                    "a registry texture a making will show is made before the view lock is taken, with no lock held"
                } else {
                    "makes of registry textures under the view lock counted (no change)"
                }
            );
            started();
        }
        m
    })
}

fn epoch() -> Instant {
    static AT: OnceLock<Instant> = OnceLock::new();
    *AT.get_or_init(Instant::now)
}

/// The first switch on: the reporting thread and the exit line.
fn started() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        let _ = epoch();
        crate::stall::on_exit(|| line(true));
        let spawned = std::thread::Builder::new().name("larp-viewhold-report".into()).spawn(|| {
            loop {
                std::thread::sleep(Duration::from_secs(5));
                line(false);
            }
        });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "LARP_VIEW_HOLD / LARP_TEX_BEFORE_LOCK: no report thread (line at exit only)");
        }
    });
}

// ---------------------------------------------------------------- sites

/// Hold lengths counted: over 1, 5, 20, 100 ms.
const BOUNDS_NS: [u64; 4] = [1_000_000, 5_000_000, 20_000_000, 100_000_000];

// ---------------------------------------------------------------- counters

// `LARP_TEX_BEFORE_LOCK` counters.
#[derive(Clone, Copy)]
enum B {
    /// Under the lock: makes made here (what `1` moves), their ns; waits for another's make, their ns.
    UnderMade,
    UnderMadeNs,
    UnderWaited,
    UnderWaitedNs,
    /// `1`: records read ahead; registry textures found not made.
    Peeks,
    Found,
    /// Made ahead here, their ns; found made by another meanwhile (waited), their ns.
    AheadMade,
    AheadNs,
    AheadWaited,
    AheadWaitedNs,
    /// Made ahead and used by the making; unused: the hold kept the old
    /// texture, a freed slot held, other (must be zero).
    Used,
    UnusedKept,
    UnusedFreed,
    UnusedOther,
    /// Must be zero: made ahead under a view lock or the registry; a view
    /// lock taken while holding the registry.
    AheadUnderLock,
    Inversion,
}
const BN: usize = B::Inversion as usize + 1;
static BC: [AtomicU64; BN] = [const { AtomicU64::new(0) }; BN];
static BC_TOTAL: [AtomicU64; BN] = [const { AtomicU64::new(0) }; BN];
static UNDER_LONGEST_NS: AtomicU64 = AtomicU64::new(0);
static AHEAD_LONGEST_NS: AtomicU64 = AtomicU64::new(0);
/// Run maxima of the two above (for the exit line, which says "the whole run").
static UNDER_RUN_LONGEST_NS: AtomicU64 = AtomicU64::new(0);
static AHEAD_RUN_LONGEST_NS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// View locks this thread holds (with a guard: either switch on).
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    /// Inside `crate::texevents` `with_registry` (either switch on).
    static IN_REGISTRY: Cell<u32> = const { Cell::new(0) };
    /// `1`: the texture made ahead for the making now (its `Hosted`'s
    /// address; 0 none) and whether a hold kept / a freed slot held.
    static AHEAD: Cell<usize> = const { Cell::new(0) };
    static AHEAD_WHY: Cell<u8> = const { Cell::new(0) };
    /// `LARP_VIEW_OUTSIDE_LOCK=verify|1`: the record key and resource
    /// identity the fetch ahead found (0: none), and the identity the
    /// making's own fetch found under the lock.
    static PREP_KEY: Cell<u64> = const { Cell::new(0) };
    static PREP_ID: Cell<usize> = const { Cell::new(0) };
    static UNDER_ID: Cell<usize> = const { Cell::new(0) };
    static PREP_CHANGED: Cell<bool> = const { Cell::new(false) };
}

// ---------------------------------------------------------------- the fetch's own parts

/// Parts of a buffer copy's fetch (`crate::shadow` `lookup` / `loose` /
/// `fed_for`), timed on a thread whose sub-timers are on: in each fetch of a
/// view making with `LARP_VIEW_HOLD` ([`fetch_timer`]; under the view lock
/// or ahead of it), and on the `LARP_BUFFER_AHEAD` worker. The first four
/// are WAITS for a lock; the others WORK, whose thread CPU time is read too
/// (they run only when a copy is made), so a wait inside them (a card or
/// fence wait, the copy queue, a driver lock, preemption) shows as wall
/// time off the CPU.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sub {
    /// The copy table's read lock taken (a wait behind a writer).
    TableRead = 0,
    /// The copy table's write lock taken (a wait behind readers or a writer).
    TableWrite = 1,
    /// The copy made: committed buffer (and card buffer), or a loose window,
    /// or the fed heap's copy (with its own lock's wait, [`Sub::FedLock`]).
    Create = 2,
    /// Of [`Sub::Create`]: the buffer in the card's memory (`card_for`).
    Card = 3,
    /// Upload memory made for the first upload.
    UploadAlloc = 4,
    /// The first upload: title bytes read into upload memory, queued.
    Copy = 5,
    /// The loose windows' lock taken.
    WindowsLock = 6,
    /// Of [`Sub::Create`]: the fed heap's making lock taken.
    FedLock = 7,
}
pub(crate) const NS_SUB: usize = 8;

thread_local! {
    static SUB_ON: Cell<bool> = const { Cell::new(false) };
    static SUBS: Cell<[u64; NS_SUB]> = const { Cell::new([0; NS_SUB]) };
}

/// A fetch part under way, until dropped.
pub(crate) struct SubT(Sub, Instant);

/// Times part `s` of a fetch if this thread's sub-timers are on (off: a
/// cached load or two).
#[inline]
pub(crate) fn sub(s: Sub) -> Option<SubT> {
    if !(hold_on() || outside_ahead() || crate::bufahead::on()) || !SUB_ON.get() {
        return None;
    }
    if !(hold_on() || crate::bufahead::on()) {
        return None;
    }
    Some(SubT(s, Instant::now()))
}

impl Drop for SubT {
    fn drop(&mut self) {
        let ns = self.1.elapsed().as_nanos() as u64;
        let mut v = SUBS.get();
        v[self.0 as usize] += ns;
        SUBS.set(v);
    }
}

/// This thread's sub-timers on or off (the `LARP_BUFFER_AHEAD` worker).
pub(crate) fn subs_on(on: bool) {
    SUB_ON.set(on);
    if on {
        SUBS.set([0; NS_SUB]);
    }
}

/// This thread's sub-times since they were last taken, zeroed.
pub(crate) fn subs_take() -> [u64; NS_SUB] {
    SUBS.replace([0; NS_SUB])
}

/// Whether this thread holds a view lock (with a guard: a switch of this
/// module on).
pub(crate) fn holding() -> bool {
    DEPTH.get() > 0
}

// ---- the copy table's holders (`crate::shadow` `buffers` / `buffers_mut`)

/// Holders of the copy table by site: holds of 1 ms+ (n, ns, longest), and
/// fetches of 1 ms+ that waited behind one of theirs (n, ns waited).
struct Holder {
    site: &'static std::panic::Location<'static>,
    write: bool,
    long_n: u64,
    long_ns: u64,
    longest: u64,
}
static HOLDERS: Mutex<Vec<Holder>> = Mutex::new(Vec::new());

fn holder_add(site: &'static std::panic::Location<'static>, write: bool, f: impl FnOnce(&mut Holder)) {
    let mut g = HOLDERS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(h) = g.iter_mut().find(|h| std::ptr::eq(h.site, site) && h.write == write) {
        f(h);
        return;
    }
    if g.len() >= 32 {
        return;
    }
    let mut h = Holder { site, write, long_n: 0, long_ns: 0, longest: 0 };
    f(&mut h);
    g.push(h);
}

/// Whether the copy table's takes are timed (`LARP_VIEW_HOLD`).
#[inline]
pub(crate) fn table_timed() -> bool {
    hold_on()
}

/// A take of the copy table at `site` (`write`), had at `took`, is let go.
#[inline]
pub(crate) fn table_let_go(site: &'static std::panic::Location<'static>, write: bool, took: Instant) {
    let now = Instant::now();
    let ns = now.saturating_duration_since(took).as_nanos() as u64;
    if ns < 100_000 {
        return;
    }
    if ns >= BOUNDS_NS[0] {
        holder_add(site, write, |h| {
            h.long_n += 1;
            h.long_ns += ns;
            h.longest = h.longest.max(ns);
        });
    }
}

// ---- one fetch


// ---------------------------------------------------------------- LARP_VIEW_OUTSIDE_LOCK

#[derive(Clone, Copy)]
enum O {
    /// Under the lock: makings whose resource fetch took 1 ms+ (report:
    /// what `1` moves; verify/1: must be near 0), their fetch ns; all fetch ns.
    UnderSlow,
    UnderSlowNs,
    UnderNs,
    /// Ahead: fetches, their ns, those of 1 ms+, their ns; records skipped (slot unchanged, by its key).
    Ahead,
    AheadNs,
    AheadSlow,
    AheadSlowNs,
    Skipped,
    /// verify|1: the record changed between the read ahead and the lock
    /// (the making made from the new one, as always).
    Changed,
    /// Must be zero: the making's own fetch found another resource than
    /// the fetch ahead, its record unchanged.
    Differs,
    /// verify|1: compares made (same record, both fetched).
    Compared,
    /// Must be zero: a fetch ahead with a view lock or the registry held.
    AheadUnderLock,
    /// Fetches ahead that made a copy / found it made; their table-lock
    /// waits (ns); records skipped because this thread fetched the same
    /// record ahead lately ([`ahead_seen`]).
    AheadMadeNew,
    AheadFoundMade,
    AheadTableWaitNs,
    SeenSkip,
}
const ON: usize = O::SeenSkip as usize + 1;

thread_local! {
    /// Hot counters of this thread not yet added ([`hot_add`]), and adds.
    static HOT: Cell<([u64; ON], u32)> = const { Cell::new(([0; ON], 0)) };
    /// `LARP_VIEW_OUTSIDE_LOCK=verify|1`: records this thread fetched ahead
    /// lately (key, frame), by a hash of the key.
    static SEEN: std::cell::RefCell<Vec<(u64, u64)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The per-thread seen cache on (`LARP_VIEW_OUTSIDE_LOCK_SEEN`, default on
/// with verify|1; `0` off).
fn seen_on() -> bool {
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| std::env::var("LARP_VIEW_OUTSIDE_LOCK_SEEN").map_or(true, |v| v.trim() != "0"))
}

static OC: [AtomicU64; ON] = [const { AtomicU64::new(0) }; ON];
static OC_TOTAL: [AtomicU64; ON] = [const { AtomicU64::new(0) }; ON];
static OUT_LONGEST_UNDER: AtomicU64 = AtomicU64::new(0);
static OUT_LONGEST_AHEAD: AtomicU64 = AtomicU64::new(0);
/// The run's own maxima of the two above (the 5 s ones are swapped to 0 by
/// each line; the exit line said "the whole run" over the last window only).
static OUT_RUN_LONGEST_UNDER: AtomicU64 = AtomicU64::new(0);
static OUT_RUN_LONGEST_AHEAD: AtomicU64 = AtomicU64::new(0);

// ---------------------------------------------------------------- the hold



// ---------------------------------------------------------------- makes under the lock

// ---------------------------------------------------------------- `1`: made ahead


// ---------------------------------------------------------------- the line

fn line(exit: bool) {
    let when = if exit { "at exit, since the last line" } else { "the last 5 s" };
    let ms = |ns: u64| ns as f64 / 1e6;
    let m = before_mode();
    if m != 0 {
        let c: [u64; BN] = if exit {
            BC_TOTAL.each_ref().map(|a| a.load(Relaxed))
        } else {
            BC.each_ref().map(|a| a.swap(0, Relaxed))
        };
        let under_long = UNDER_LONGEST_NS.swap(0, Relaxed);
        let ahead_long = AHEAD_LONGEST_NS.swap(0, Relaxed);
        let (under_long, ahead_long) = if exit {
            (UNDER_RUN_LONGEST_NS.load(Relaxed).max(under_long), AHEAD_RUN_LONGEST_NS.load(Relaxed).max(ahead_long))
        } else {
            (under_long, ahead_long)
        };
        let g = |b: B| c[b as usize];
        let what = if exit { "at exit, the whole run" } else { when };
        if m == 1 {
            tracing::info!(
                "tex before lock (LARP_TEX_BEFORE_LOCK=report) {what}: makings that made a registry texture under the \
                 view lock (would be moved by =1) {} taking {:.3} ms, longest {:.3} ms; makings that waited under the \
                 lock for another thread's make of it {} taking {:.3} ms; view lock taken while holding the registry \
                 {} (must be zero)",
                g(B::UnderMade),
                ms(g(B::UnderMadeNs)),
                ms(under_long),
                g(B::UnderWaited),
                ms(g(B::UnderWaitedNs)),
                g(B::Inversion),
            );
        } else {
            tracing::info!(
                "tex before lock (LARP_TEX_BEFORE_LOCK=1) {what}: records read ahead {}, registry textures found unmade \
                 {}; made ahead (no lock held) {} taking {:.3} ms, longest {:.3} ms; found being made by another {} \
                 waiting {:.3} ms; made ahead and used by the making {}; unused: a hold kept the old texture (the \
                 drain uses it) {}, a freed slot held {}, other {} (must be zero); still made under the lock {} taking \
                 {:.3} ms (must be zero; a record written between the read ahead and the lock can make one), waited \
                 under the lock for another's make {} taking {:.3} ms; made ahead under a view lock or the registry {} \
                 (must be zero); view lock taken while holding the registry {} (must be zero)",
                g(B::Peeks),
                g(B::Found),
                g(B::AheadMade),
                ms(g(B::AheadNs)),
                ms(ahead_long),
                g(B::AheadWaited),
                ms(g(B::AheadWaitedNs)),
                g(B::Used),
                g(B::UnusedKept),
                g(B::UnusedFreed),
                g(B::UnusedOther),
                g(B::UnderMade),
                ms(g(B::UnderMadeNs)),
                g(B::UnderWaited),
                ms(g(B::UnderWaitedNs)),
                g(B::AheadUnderLock),
                g(B::Inversion),
            );
        }
    }
    let om = outside_mode();
    if om != 0 {
        let c: [u64; ON] = if exit {
            OC_TOTAL.each_ref().map(|a| a.load(Relaxed))
        } else {
            OC.each_ref().map(|a| a.swap(0, Relaxed))
        };
        let g = |o: O| c[o as usize];
        let under_long = OUT_LONGEST_UNDER.swap(0, Relaxed);
        let ahead_long = OUT_LONGEST_AHEAD.swap(0, Relaxed);
        // At exit: the run's own maxima (counts are run totals already).
        let (under_long, ahead_long) = if exit {
            (
                OUT_RUN_LONGEST_UNDER.load(Relaxed).max(under_long),
                OUT_RUN_LONGEST_AHEAD.load(Relaxed).max(ahead_long),
            )
        } else {
            (under_long, ahead_long)
        };
        let what = if exit { "at exit, the whole run (longest = run maximum)" } else { when };
        let inversions = BC_TOTAL[B::Inversion as usize].load(Relaxed);
        if om == 1 {
            tracing::info!(
                "view outside lock (LARP_VIEW_OUTSIDE_LOCK=report) {what}: resource fetch under the view lock {:.3} ms \
                 in all; makings whose fetch took 1 ms+ (would be moved by =1) {} taking {:.3} ms, longest {:.3} ms",
                ms(g(O::UnderNs)),
                g(O::UnderSlow),
                ms(g(O::UnderSlowNs)),
                ms(under_long),
            );
        } else {
            tracing::info!(
                "view outside lock (LARP_VIEW_OUTSIDE_LOCK={}) {what}: fetched ahead (no lock held) {} taking {:.3} ms, \
                 of 1 ms+ {} taking {:.3} ms, longest {:.3} ms; records skipped (slot shows them) {}; under the lock: \
                 fetch {:.3} ms in all, of 1 ms+ {} taking {:.3} ms, longest {:.3} ms (should be near 0); record changed \
                 between the read ahead and the lock {} (made from the new one); compared {}, the making's resource \
                 differs from the one fetched ahead {} (must be zero); fetched ahead under a view lock or the registry {} \
                 (must be zero); view lock taken while holding the registry {} in the run (must be zero); fetches \
                 ahead that made a copy {} / found it made {}, their table-lock waits {:.3} ms; records skipped as \
                 fetched ahead by this thread lately (LARP_VIEW_OUTSIDE_LOCK_SEEN, {}) {} (hot counts added per \
                 thread in steps of 256)",
                if om == 2 { "verify" } else { "1" },
                g(O::Ahead),
                ms(g(O::AheadNs)),
                g(O::AheadSlow),
                ms(g(O::AheadSlowNs)),
                ms(ahead_long),
                g(O::Skipped),
                ms(g(O::UnderNs)),
                g(O::UnderSlow),
                ms(g(O::UnderSlowNs)),
                ms(under_long),
                g(O::Changed),
                g(O::Compared),
                g(O::Differs),
                g(O::AheadUnderLock),
                inversions,
                g(O::AheadMadeNew),
                g(O::AheadFoundMade),
                ms(g(O::AheadTableWaitNs)),
                if seen_on() { "on" } else { "off" },
                g(O::SeenSkip),
            );
        }
    }
}
