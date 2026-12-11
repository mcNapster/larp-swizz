//! (swizz) A record (`LARP_REACTIVE_TRACE=0`: none) of what is drawn into the
//! picture DLSS upscales (its colour input), for a reactive mask of our own
//! (the title names none: `crate::dlss`, `MASK_SEEN`). Two frames each time
//! a file `reactive-trace.go` is put in the logs folder (it is taken away
//! as the trace starts; looked for about once a second): every draw
//! into that texture, by host list in the order recorded, with its pipeline
//! and its blend, depth and targets; and the order the lists went to the
//! card. Written to `reactive-trace.txt` in the logs folder (beside the
//! program's working folder's `logs`). Off: nothing is looked at.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// The upscaler's colour input (a title resource) at its last dispatch.
static COLOUR: AtomicUsize = AtomicUsize::new(0);
/// Whether draws are being written down now.
static ON: AtomicBool = AtomicBool::new(false);
/// Dispatches since the window opened.
static IN_WINDOW: AtomicU64 = AtomicU64::new(0);
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static START: OnceLock<Instant> = OnceLock::new();
/// The windows opened so far.
static WINDOWS: AtomicU64 = AtomicU64::new(0);
/// When the folder was last looked at, in seconds since the first dispatch.
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// Frames each window lasts.
const FRAMES: u64 = 2;

fn wanted() -> bool {
    static W: OnceLock<bool> = OnceLock::new();
    *W.get_or_init(|| {
        // On unless `LARP_REACTIVE_TRACE=0`: it costs a look at the folder once a second.
        let on = std::env::var("LARP_REACTIVE_TRACE").map_or(true, |v| v.trim() != "0");
        if on {
            tracing::info!("reactive trace: draws into the upscaled picture are written down when logs\\reactive-trace.go is there (LARP_REACTIVE_TRACE)");
        }
        on
    })
}

fn push(line: String) {
    LINES.lock().unwrap_or_else(|e| e.into_inner()).push(line);
}

/// The upscaler's dispatch with `colour` as its input, recorded on `list`.
pub(crate) fn dispatched(colour: usize, list: u64) {
    if !wanted() {
        return;
    }
    COLOUR.store(colour, Relaxed);
    let start = *START.get_or_init(Instant::now);
    let secs = start.elapsed().as_secs();
    if ON.load(Relaxed) {
        push(format!("== upscaler dispatch on list {list}, colour {colour:#x}"));
        if IN_WINDOW.fetch_add(1, Relaxed) + 1 >= FRAMES {
            ON.store(false, Relaxed);
            push(format!("== window {} closed", WINDOWS.load(Relaxed)));
            write();
        }
        return;
    }
    if LOOKED.swap(secs, Relaxed) == secs {
        return;
    }
    let go = std::env::current_dir().unwrap_or_default().join("logs").join("reactive-trace.go");
    if std::fs::remove_file(&go).is_ok() {
        let n = WINDOWS.fetch_add(1, Relaxed) as usize;
        IN_WINDOW.store(0, Relaxed);
        push(format!("== window {} opened at {secs} s, colour {colour:#x}", n + 1));
        ON.store(true, Relaxed);
    }
}

/// A draw recorded on `list` into `targets` (title resources) with the
/// title's pipeline `pipeline`.
pub(crate) fn drawn(list: u64, targets: &[usize], depth: usize, pipeline: usize) {
    if !ON.load(Relaxed) {
        return;
    }
    let colour = COLOUR.load(Relaxed);
    let Some(slot) = targets.iter().position(|&t| t == colour) else { return };
    let (name, state) = match crate::pipeline::host_pipeline(pipeline as crate::object::This) {
        Some(p) => (p.name.clone(), p.state.split("; ").filter(|s| s.starts_with("blend") || s.starts_with("depth")).collect::<Vec<_>>().join("; ")),
        None => ("?".to_owned(), String::new()),
    };
    push(format!("draw list {list} slot {slot} of {} depth {} pipeline {pipeline:#x} [{name}] {state}", targets.len(), depth != 0));
}

/// A host list sent to the card, in order.
pub(crate) fn submitted(list: u64) {
    if ON.load(Relaxed) {
        push(format!("sent list {list}"));
    }
}

fn write() {
    let lines = std::mem::take(&mut *LINES.lock().unwrap_or_else(|e| e.into_inner()));
    let path = std::env::current_dir().unwrap_or_default().join("logs").join("reactive-trace.txt");
    use std::io::Write;
    match std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        Ok(mut f) => {
            for l in &lines {
                let _ = writeln!(f, "{l}");
            }
            tracing::info!(lines = lines.len(), path = %path.display(), "reactive trace: a window written");
        }
        Err(e) => tracing::warn!(error = %e, "reactive trace: not written"),
    }
}
