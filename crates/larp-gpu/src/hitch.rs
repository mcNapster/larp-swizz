//! `LARP_HITCH_LOG=<ms>` (swizz; off when unset, `1` is 50): a line for
//! each frame whose time between presents is `<ms>` or more, with what the
//! layer did in it and in the frames before it, so the hitches of a drive
//! can be sorted by cause. Normal frames write nothing.
//!
//! Each frame (the meter's present count) notes, from counters the layer
//! keeps anyway: the time preparing the title's submissions, the time
//! waiting for the card, the landing's copies back (time and bytes), the
//! preparing copies' bytes, the pipelines loaded or compiled, the title
//! threads' waits for pipelines being made (count and time), the draws,
//! and the pipelines being made now. A hitch line gives the frame and the
//! three before it, and what is left of the frame's time once the layer's
//! own (`rest`: the title's work, or a wait the layer does not count).
//!
//! Lines are rate-limited to 20 a 5 s window (the rest counted); a summary
//! at exit counts the hitches by their largest part.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// Title threads' waits for pipelines being made: count and microseconds.
pub(crate) static PIPE_WAITS: AtomicU64 = AtomicU64::new(0);
pub(crate) static PIPE_WAIT_US: AtomicU64 = AtomicU64::new(0);

/// The card's time of the title's host lists landed, per host queue
/// (graphics, compute), in microseconds: each list's first timestamp to its
/// close (`crate::cardzones`, which takes only those two while the hitch
/// log alone asks for them). A list lands a frame or two after its frame
/// is presented, so a hitch line gives the frames after it too.
pub(crate) static CARD_US: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// `Host::texture_send`'s parts, microseconds since the start (hitch log
/// on only): see [`TEX_NAMES`].
pub(crate) static TEX_US: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];
pub(crate) const TEX_NAMES: [&str; 9] = [
    "mips", "drain_textures_made", "drain_copies_sent", "drain_mirrors", "drain_remakes", "flips", "lingered",
    "mips_new_textures", "mips_remakes",
];
/// Textures the drain made itself, uploads drained, mip ops, textures the
/// mips' send made itself, slots it made again.
pub(crate) static TEX_N: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

/// Adds the time since `since` to [`TEX_US`]`[part]`, and returns now.
#[inline]
pub(crate) fn tex_part(part: usize, since: Instant) -> Instant {
    let now = Instant::now();
    TEX_US[part].fetch_add(now.saturating_duration_since(since).as_micros() as u64, Relaxed);
    now
}

/// A landed list's `ticks` of the card's clock on host queue `queue`.
pub(crate) fn card_ticks(queue: usize, ticks: u64) {
    static HZ: [OnceLock<u64>; 2] = [OnceLock::new(), OnceLock::new()];
    let Some(slot) = HZ.get(queue) else { return };
    let hz = *slot.get_or_init(|| {
        crate::host::host().and_then(|h| h.queue_clock(queue)).map_or(0, |(_, hz)| hz)
    });
    if hz != 0 {
        CARD_US[queue].fetch_add(ticks.saturating_mul(1_000_000) / hz, Relaxed);
    }
}

/// The threshold in microseconds, or `None` when off.
pub(crate) fn threshold_us() -> Option<u64> {
    static T: OnceLock<Option<u64>> = OnceLock::new();
    *T.get_or_init(|| {
        let v = std::env::var("LARP_HITCH_LOG").ok()?;
        let ms: u64 = match v.trim() {
            "" | "0" | "off" => return None,
            "1" | "on" => 50,
            n => match n.parse() {
                Ok(ms) if ms > 0 => ms,
                _ => {
                    tracing::warn!(value = n, "LARP_HITCH_LOG: a number of milliseconds (1 is 50); off");
                    return None;
                }
            },
        };
        tracing::info!(ms, "hitch log: a line for each frame of {ms} ms or more between presents");
        crate::stall::on_exit(at_exit);
        Some(ms * 1000)
    })
}

/// The meter's running totals, read once a frame.
#[derive(Clone, Copy, Default)]
pub(crate) struct Totals {
    pub prep_us: u64,
    pub gpu_us: u64,
    pub back_us: u64,
    pub back_bytes: u64,
    pub copy_bytes: u64,
}

#[derive(Clone, Copy, Default)]
struct Row {
    frame: u64,
    interval_us: u64,
    prep_us: u64,
    gpu_us: u64,
    back_us: u64,
    back_kb: u64,
    copy_kb: u64,
    made: u64,
    pipe_waits: u64,
    pipe_wait_us: u64,
    draws: u64,
    being_made: u64,
    card_g_us: u64,
    card_c_us: u64,
    /// Microseconds in each stage of `Host::submit` (`crate::submitzones`).
    stages: [u32; crate::submitzones::PLACES],
    tex: [u32; 9],
    tex_n: [u32; 6],
}

struct State {
    last: Totals,
    made: u64,
    pipe_waits: u64,
    pipe_wait_us: u64,
    draws: u64,
    card: [u64; 2],
    stages: [u64; crate::submitzones::PLACES],
    tex: [u64; 9],
    tex_n: [u64; 6],
    rows: VecDeque<Row>,
    window: Instant,
    said: u32,
    unsaid: u64,
    /// Hitches by their largest part: card, prepare, pipelines, copies back, rest.
    by_cause: [u64; 6],
    longest_us: u64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

const CAUSES: [&str; 6] = ["card", "prepare", "pipelines", "copies_back", "rest", "gpu"];

/// A presented frame: `interval_us` since the one before, `totals` the
/// meter's counters now (they are zeroed by the meter's line: see
/// [`zeroed`]).
pub(crate) fn frame(interval_us: Option<u64>, totals: Totals) {
    let Some(limit) = threshold_us() else { return };
    let made = crate::pipeline::pipelines_made();
    let pipe_waits = PIPE_WAITS.load(Relaxed);
    let pipe_wait_us = PIPE_WAIT_US.load(Relaxed);
    let draws = crate::draw::drawn();
    let card = [CARD_US[0].load(Relaxed), CARD_US[1].load(Relaxed)];
    let stages: [u64; crate::submitzones::PLACES] = std::array::from_fn(|i| crate::submitzones::STAGE_US[i].load(Relaxed));
    let tex: [u64; 9] = std::array::from_fn(|i| TEX_US[i].load(Relaxed));
    let tex_n: [u64; 6] = std::array::from_fn(|i| TEX_N[i].load(Relaxed));
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = guard.get_or_insert_with(|| State {
        last: totals,
        made,
        pipe_waits,
        pipe_wait_us,
        draws,
        card,
        stages,
        tex,
        tex_n,
        rows: VecDeque::with_capacity(7),
        window: Instant::now(),
        said: 0,
        unsaid: 0,
        by_cause: [0; 6],
        longest_us: 0,
    });
    let d = |now: u64, before: u64| now.saturating_sub(before);
    let row = Row {
        frame: crate::frame::current(),
        interval_us: interval_us.unwrap_or(0),
        prep_us: d(totals.prep_us, st.last.prep_us),
        gpu_us: d(totals.gpu_us, st.last.gpu_us),
        back_us: d(totals.back_us, st.last.back_us),
        back_kb: d(totals.back_bytes, st.last.back_bytes) >> 10,
        copy_kb: d(totals.copy_bytes, st.last.copy_bytes) >> 10,
        made: d(made, st.made),
        pipe_waits: d(pipe_waits, st.pipe_waits),
        pipe_wait_us: d(pipe_wait_us, st.pipe_wait_us),
        draws: d(draws, st.draws),
        being_made: crate::pipeline::being_made(),
        card_g_us: d(card[0], st.card[0]),
        card_c_us: d(card[1], st.card[1]),
        stages: std::array::from_fn(|i| d(stages[i], st.stages[i]).min(u64::from(u32::MAX)) as u32),
        tex: [0; 9],
        tex_n: [0; 6],
    };
    st.stages = stages;
    let row = Row {
        tex: std::array::from_fn(|i| d(tex[i], st.tex[i]).min(u64::from(u32::MAX)) as u32),
        tex_n: std::array::from_fn(|i| d(tex_n[i], st.tex_n[i]).min(u64::from(u32::MAX)) as u32),
        ..row
    };
    (st.tex, st.tex_n) = (tex, tex_n);
    (st.last, st.made, st.pipe_waits, st.pipe_wait_us, st.draws, st.card) =
        (totals, made, pipe_waits, pipe_wait_us, draws, card);
    // Three frames before, the frame looked at, two after (whose landed
    // card time is the frame's own, mostly).
    if st.rows.len() == 6 {
        st.rows.pop_front();
    }
    st.rows.push_back(row);
    if st.rows.len() < 3 {
        return;
    }
    let at = st.rows.len() - 3;
    let row = st.rows[at];
    if row.interval_us < limit {
        return;
    }
    let rest = row.interval_us.saturating_sub(row.prep_us + row.gpu_us + row.back_us + row.pipe_wait_us);
    let parts = [row.gpu_us, row.prep_us, row.pipe_wait_us, row.back_us, rest];
    let mut cause = (0..5).max_by_key(|&i| parts[i]).unwrap_or(4);
    // The card's time of the frame lands with it or within two frames:
    // where the rest is the largest part and the card was busy for most
    // of the frame, the card set its length.
    let gpu = st.rows.iter().skip(at).map(|r| r.card_g_us).max().unwrap_or(0);
    if cause == 4 && gpu * 10 >= row.interval_us * 8 {
        cause = 5;
    }
    st.by_cause[cause] += 1;
    st.longest_us = st.longest_us.max(row.interval_us);
    if st.window.elapsed().as_secs() >= 5 {
        if st.unsaid > 0 {
            tracing::info!(unsaid = st.unsaid, "hitch log: lines left out in the last window (more than 20)");
        }
        (st.window, st.said, st.unsaid) = (Instant::now(), 0, 0);
    }
    if st.said >= 20 {
        st.unsaid += 1;
        return;
    }
    st.said += 1;
    let ms = |us: u64| us as f64 / 1000.0;
    let show = |r: &Row| {
        format!(
            "{:.1}ms(prep {:.1} cardwait {:.1} gpu {:.1}+{:.1} pipes {}/{:.1}ms copy {}KB)",
            ms(r.interval_us),
            ms(r.prep_us),
            ms(r.gpu_us),
            ms(r.card_g_us),
            ms(r.card_c_us),
            r.pipe_waits,
            ms(r.pipe_wait_us),
            r.copy_kb
        )
    };
    let before: Vec<String> = st.rows.iter().take(at).map(show).collect();
    let after: Vec<String> = st.rows.iter().skip(at + 1).map(show).collect();
    tracing::info!(
        "hitch: frame {} took {:.1} ms; largest part {}: cardwait {:.1} ms, prepare {:.1} ms, pipeline waits {} for {:.1} ms, \
         copies back {:.1} ms {} KB, rest {:.1} ms; copies up {} KB, pipelines made {}, being made {}, draws {}; submit stages: {}; texture_send parts: {} (textures made by the drain {}, uploads {}, mip ops {}, made by the mips {}, slots remade by the mips {}, mirrors {}); card time landed {:.1} ms graphics + {:.1} compute; \
         frames before: {}; after: {}",
        row.frame,
        ms(row.interval_us),
        CAUSES[cause],
        ms(row.gpu_us),
        ms(row.prep_us),
        row.pipe_waits,
        ms(row.pipe_wait_us),
        ms(row.back_us),
        row.back_kb,
        ms(rest),
        row.copy_kb,
        row.made,
        row.being_made,
        row.draws,
        {
            let mut by: Vec<(u32, &str)> =
                row.stages.iter().copied().zip(crate::submitzones::NAMES).filter(|(us, _)| *us >= 500).collect();
            by.sort_unstable_by(|a, b| b.0.cmp(&a.0));
            by.iter().take(6).map(|(us, n)| format!("{n} {:.1}", f64::from(*us) / 1000.0)).collect::<Vec<_>>().join(", ")
        },
        {
            let mut by: Vec<(u32, &str)> = row.tex.iter().copied().zip(TEX_NAMES).filter(|(us, _)| *us >= 300).collect();
            by.sort_unstable_by(|a, b| b.0.cmp(&a.0));
            by.iter().map(|(us, n)| format!("{n} {:.1}", f64::from(*us) / 1000.0)).collect::<Vec<_>>().join(", ")
        },
        row.tex_n[0],
        row.tex_n[1],
        row.tex_n[2],
        row.tex_n[3],
        row.tex_n[4],
        row.tex_n[5],
        ms(row.card_g_us),
        ms(row.card_c_us),
        before.join(", "),
        after.join(", ")
    );
}

/// The meter zeroed its totals (its once-a-second line): the next frame
/// counts from zero.
pub(crate) fn zeroed() {
    if threshold_us().is_none() {
        return;
    }
    if let Some(st) = STATE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        st.last = Totals::default();
    }
}

fn at_exit() {
    let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(st) = guard.as_ref() else { return };
    let total: u64 = st.by_cause.iter().sum();
    let parts: Vec<String> = CAUSES.iter().zip(st.by_cause).map(|(c, n)| format!("{c} {n}")).collect();
    tracing::info!(
        "hitch log: summary at exit: {total} hitches, the longest {:.1} ms; by largest part: {}",
        st.longest_us as f64 / 1000.0,
        parts.join(", ")
    );
}
