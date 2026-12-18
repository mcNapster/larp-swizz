//! (swizz) Workers woken at the main thread's joins (`LARP_JOIN_WAKE=off|report|on`).
//!
//! The title's main thread runs each frame's world update as task graphs: it queues jobs into
//! its job pools and then waits for the graph at a join (title+0x5098940, the graph's pending
//! count at +0x48, its event at +0x50, waited on with no timeout). A pool's sleeping workers
//! are woken by the title's own call (title+0x4da4240, `(pool, wanted)`), but not always as
//! soon as the jobs are there: the CPU sampling of 2026-12-17 showed no thread saturated and
//! the card waiting in short gaps, time lost in hand-offs between threads. Here, when the main
//! thread enters a join that is not done, the two job pools are read (each worker's busy flag,
//! each priority queue's push and pop counts) and, where jobs are queued while workers sleep,
//! the title's wake call is made for as many workers as there are jobs, no more: the title's
//! own way of waking them, only sooner. `report` counts the joins where that would happen and
//! wakes nothing.
//!
//! The idea is larp-more-better's (`joinwake.rs`, GPL-3.0-or-later, by its authors), with its
//! offsets for this build of the title (image b99f876b74d4a77f), each checked here against the
//! code before anything is placed; the code is ours.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

/// The join: `push rsi; sub rsp, 0x20` (detoured), the graph in rcx.
const JOIN_AT: usize = 0x509_8940;
const JOIN_ENTRY: [u8; 5] = [0x56, 0x48, 0x83, 0xec, 0x20];
/// The rest of the join as read (`mov eax, [rcx+0x48]` and on), compared, not changed.
const JOIN_NEXT: [u8; 3] = [0x8b, 0x41, 0x48];
/// The pools' wake call: `push r14; push rsi; push rdi; push rbp; push rbx; sub rsp, 0x20;
/// mov esi, [rcx+0x14]` (the pool's worker count).
const WAKE_AT: usize = 0x4da_4240;
const WAKE_ENTRY: [u8; 13] = [0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x20, 0x8b, 0x71, 0x14];
/// The job pools: 0x40 bytes each, in the image's data. Of a pool: +0 its workers (0x40 bytes
/// each, busy at +0x10), +8 its queues (0x6008 bytes each, by priority level: push count at +0,
/// pop count at +4), +0x10 its own index, +0x14 its worker count, +0x18 its highest level.
const POOLS_AT: usize = 0x71b_fd00;
const POOL_SIZE: usize = 0x40;
const WORKER_SIZE: usize = 0x40;
const QUEUE_SIZE: usize = 0x6008;

static MODE: AtomicU32 = AtomicU32::new(0);
const OFF: u32 = 0;
const REPORT: u32 = 1;
const ON: u32 = 2;
static BASE: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

/// Joins by the main thread not done at entry; of them with jobs queued while a worker of their
/// pool slept; workers woken (or that would be, reporting).
static JOINS: AtomicU64 = AtomicU64::new(0);
static STRANDED: AtomicU64 = AtomicU64::new(0);
static WOKEN: AtomicU64 = AtomicU64::new(0);
static LAST_SAID: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// Whether this thread is the title's main thread (0 not known yet, 1 no, 2 yes).
    static MAIN: Cell<u8> = const { Cell::new(0) };
}

fn is_main() -> bool {
    MAIN.with(|m| {
        if m.get() == 0 {
            m.set(if std::thread::current().name() == Some("title-main") { 2 } else { 1 });
        }
        m.get() == 2
    })
}

/// A pool's workers, how many of them are busy, and the jobs queued in it.
struct Pool {
    at: usize,
    workers: u32,
    busy: u32,
    queued: u32,
}

/// Pool `i` as it stands, if it looks made (its fields in their ranges).
fn pool(i: usize) -> Option<Pool> {
    let at = BASE.load(Relaxed) + POOLS_AT + i * POOL_SIZE;
    let word = |a: usize| {
        // SAFETY: a field of a pool object in the title's mapped image or of the arrays it points
        // to (checked made above each use), read as the title's own threads update it.
        unsafe { (*(a as *const AtomicU32)).load(Relaxed) }
    };
    // SAFETY: the pool object, in the image's data.
    let (worker_array, queue_array) =
        unsafe { ((at as *const usize).read_volatile(), ((at + 8) as *const usize).read_volatile()) };
    let (index, workers, levels) = (word(at + 0x10), word(at + 0x14), word(at + 0x18) as i32);
    if worker_array == 0 || queue_array == 0 || index as usize != i || !(1..=64).contains(&workers) || !(0..16).contains(&levels) {
        return None;
    }
    let busy = (0..workers as usize).filter(|k| word(worker_array + k * WORKER_SIZE + 0x10) != 0).count() as u32;
    let queued = (0..=levels as usize)
        .map(|l| {
            let q = queue_array + l * QUEUE_SIZE;
            word(q).wrapping_sub(word(q + 4))
        })
        // A count read mid-update: past a queue's 2048 places it is not a count.
        .filter(|&d| d <= 2048)
        .sum();
    Some(Pool { at, workers, busy, queued })
}

type Join = extern "system" fn(usize) -> usize;
type Wake = extern "system" fn(usize, u32);

extern "system" fn join(graph: usize) -> usize {
    let mode = MODE.load(Relaxed);
    if mode != OFF && graph != 0 && is_main() {
        // SAFETY: the title's task graph, its pending count at +0x48 (as the join reads it).
        let pending = unsafe { ((graph + 0x48) as *const u32).read_volatile() };
        if pending != 0 {
            JOINS.fetch_add(1, Relaxed);
            let mut stranded = false;
            for i in 0..2 {
                let Some(p) = pool(i) else { continue };
                let idle = p.workers - p.busy;
                let wanted = p.queued.min(idle);
                if wanted == 0 {
                    continue;
                }
                stranded = true;
                WOKEN.fetch_add(u64::from(wanted), Relaxed);
                if mode == ON {
                    // SAFETY: the title's wake call (its entry compared at install) on one of its
                    // pools: as many workers awake as are busy now and wanted for the jobs.
                    let wake = unsafe { std::mem::transmute::<usize, Wake>(BASE.load(Relaxed) + WAKE_AT) };
                    wake(p.at, p.busy + wanted);
                }
            }
            if stranded {
                STRANDED.fetch_add(1, Relaxed);
            }
            say();
        }
    }
    // SAFETY: the title's join as it was (the detour's), of this signature.
    let original = unsafe { std::mem::transmute::<usize, Join>(ORIGINAL.load(Relaxed)) };
    original(graph)
}

/// Every 20,000 joins (about a minute): the counts.
fn say() {
    let joins = JOINS.load(Relaxed);
    if joins / 20_000 == LAST_SAID.load(Relaxed) {
        return;
    }
    LAST_SAID.store(joins / 20_000, Relaxed);
    let stranded = STRANDED.load(Relaxed);
    tracing::info!(
        joins,
        stranded,
        workers = WOKEN.load(Relaxed),
        "join wake ({}): the main thread's joins not done at entry, those with jobs queued while workers slept ({:.1} %), and the workers {}",
        if MODE.load(Relaxed) == ON { "on" } else { "report" },
        stranded as f64 * 100.0 / joins.max(1) as f64,
        if MODE.load(Relaxed) == ON { "woken" } else { "that would have been woken" },
    );
}

/// Places the join's hook (call before the title runs). Off unless `LARP_JOIN_WAKE` asks; nothing
/// placed where the title's code is not the code named above (another build).
pub fn install(base: usize) {
    let mode = match std::env::var("LARP_JOIN_WAKE").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "on" | "1" => ON,
        "report" => REPORT,
        _ => return,
    };
    let same = |at: usize, bytes: &[u8]| {
        // SAFETY: inside the mapped image (the offsets lie in its code).
        unsafe { std::slice::from_raw_parts((base + at) as *const u8, bytes.len()) == bytes }
    };
    if !same(WAKE_AT, &WAKE_ENTRY) || !same(JOIN_AT + JOIN_ENTRY.len(), &JOIN_NEXT) {
        tracing::warn!("join wake: the title's code is not this build's; nothing placed");
        return;
    }
    BASE.store(base, Relaxed);
    // SAFETY: the join's entry bytes are compared by the detour before anything is written; whole
    // instructions, no rip-relative operand, no branch into them; no title code runs yet.
    match unsafe { larp_loader::detour(base + JOIN_AT, &JOIN_ENTRY, &[], join as *const () as usize, &ORIGINAL) } {
        Ok(()) => {
            MODE.store(mode, Relaxed);
            tracing::info!("join wake ({}): placed at the title's task-graph join", if mode == ON { "on" } else { "report" });
        }
        Err(e) => tracing::warn!("join wake: not placed at title+{JOIN_AT:#x}: {e}"),
    }
}
