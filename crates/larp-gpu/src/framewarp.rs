//! (swizz) Frame Warp: the 3D picture turned, at its present, by the mouse
//! the game has not yet shown (step 2: without frame generation).
//!
//! Step 1 (the measurement below, kept): a frame's camera follows the
//! native look's newest run exactly (slope 1.00, r² 1.00 on swizz's PC,
//! 2026-12-11), about 14 ms before its upscaler dispatch. So at the
//! dispatch the frame's look total is noted ([`dispatched`]), and at its
//! present ([`warp_for_present`]) the turn since is the look total now plus
//! the counts no look has taken yet (`set_pending_source`): the picture's
//! layer is drawn through the rotation from the frame's camera to that
//! camera (`crate::planes`), the strip a turn uncovers filled with the
//! edge's pixels. The HUD, a layer of its own, stays as it is. Only while
//! the mouse moves; a frame generator presenting shows no warp (step 3).
//!
//! The native look (`larp_hle::mouselook`) turns raw mouse counts into the
//! heading and pitch the title's cameras read, each time its look runs
//! ([`note_look`]): the angle the mouse asked for is known exactly. At each
//! upscaler dispatch ([`dispatched`]) the frame's own camera heading and
//! pitch are read from its camera matrix. A frame's camera follows the look
//! of some run before: the run `k` looks back whose changes the camera's
//! changes match best (by least squares over frames where the mouse moved)
//! is how far behind the picture is; the age of that run at the dispatch is
//! the delay a warp at the present could take away, plus the time from the
//! dispatch to the screen.
//!
//! Every 5 s while the mouse moved (the first 40 reports): per `k`, the
//! slope (1 if the camera turns exactly as the mouse asked) and how well
//! the changes match (r²), for heading and pitch, and the run's age.

use std::sync::Mutex;
use std::time::Instant;

const RUNS: usize = 12;

struct Run {
    at: Instant,
    heading: f64,
    pitch: f64,
}

#[derive(Default, Clone, Copy)]
struct Fit {
    sxx: f64,
    sxy: f64,
    syy: f64,
    n: f64,
    age_ms: f64,
}

impl Fit {
    fn add(&mut self, x: f64, y: f64, age_ms: f64) {
        self.sxx += x * x;
        self.sxy += x * y;
        self.syy += y * y;
        self.n += 1.0;
        self.age_ms += age_ms;
    }
    /// Slope through the origin and its r².
    fn result(&self) -> (f64, f64) {
        if self.sxx <= 0.0 || self.syy <= 0.0 {
            return (0.0, 0.0);
        }
        let slope = self.sxy / self.sxx;
        (slope, (self.sxy * self.sxy) / (self.sxx * self.syy))
    }
}

type Shown = (f64, f64, [[f64; 3]; 3], f64, f64);

struct State {
    /// The title's last two frames handed over (with frame generation the
    /// generated pictures lie between them): the earlier and the later.
    prev: Option<Shown>,
    cur: Option<Shown>,
    /// Each dispatched frame's look total, camera rows (right, up, back)
    /// and field of view (vertical, radians) and aspect, oldest first.
    shown: std::collections::VecDeque<(f64, f64, [[f64; 3]; 3], f64, f64)>,
    warped: u64,
    presents: u64,
    /// Generated pictures asked for (frame generation), and asks with no frame yet.
    pictures_generated: u64,
    no_frame: u64,
    turn_sum: f64,
    age_sum: f64,
    warp_report_at: f64,
    warp_reports: u32,
    start: Option<Instant>,
    heading: f64,
    pitch: f64,
    runs: std::collections::VecDeque<Run>,
    last: Option<(f64, f64, [f64; RUNS], [f64; RUNS])>,
    fits_h: [Fit; RUNS],
    fits_p: [Fit; RUNS],
    report_at: f64,
    reports: u32,
    frames: u64,
}

static STATE: Mutex<State> = Mutex::new(State {
    prev: None,
    cur: None,
    shown: std::collections::VecDeque::new(),
    warped: 0,
    presents: 0,
    pictures_generated: 0,
    no_frame: 0,
    turn_sum: 0.0,
    age_sum: 0.0,
    warp_report_at: 10.0,
    warp_reports: 0,
    start: None,
    heading: 0.0,
    pitch: 0.0,
    runs: std::collections::VecDeque::new(),
    last: None,
    fits_h: [Fit { sxx: 0.0, sxy: 0.0, syy: 0.0, n: 0.0, age_ms: 0.0 }; RUNS],
    fits_p: [Fit { sxx: 0.0, sxy: 0.0, syy: 0.0, n: 0.0, age_ms: 0.0 }; RUNS],
    report_at: 5.0,
    reports: 0,
    frames: 0,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn measuring() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !matches!(std::env::var("LARP_FRAMEWARP_MEASURE").as_deref(), Ok("0") | Ok("off")))
}

fn on() -> bool {
    measuring() || enabled()
}

static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PENDING: std::sync::OnceLock<fn() -> (f32, f32)> = std::sync::OnceLock::new();

/// Frame Warp on or off (the Larp Swizz menu; `LARP_FRAME_WARP=1` at the start).
pub fn set_enabled(on: bool) {
    if ENABLED.swap(on, std::sync::atomic::Ordering::Relaxed) != on {
        tracing::info!(on, "framewarp: set");
    }
}

pub fn enabled() -> bool {
    static ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    ENABLED.load(std::sync::atomic::Ordering::Relaxed)
        || *ENV.get_or_init(|| matches!(std::env::var("LARP_FRAME_WARP").as_deref(), Ok("1") | Ok("on")))
}

/// What reads the counts no look has taken yet, as the heading and pitch
/// they will add (`larp_hle::mouselook::pending_turn`).
pub fn set_pending_source(source: fn() -> (f32, f32)) {
    let _ = PENDING.set(source);
}

/// The native look ran and added `heading` and `pitch` radians (the
/// mouse's, as asked). A run that added nothing is noted too (the
/// mouse still): give 0, 0.
pub fn note_look(heading: f32, pitch: f32) {
    if !on() {
        return;
    }
    let mut s = state();
    s.heading += f64::from(heading);
    s.pitch += f64::from(pitch);
    let (h, p) = (s.heading, s.pitch);
    s.runs.push_front(Run { at: Instant::now(), heading: h, pitch: p });
    s.runs.truncate(RUNS + 1);
}

fn wrap(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    (a + std::f64::consts::PI).rem_euclid(t) - std::f64::consts::PI
}

/// At an upscaler dispatch, on the thread that records it.
pub(crate) fn dispatched() {
    if !on() {
        return;
    }
    let Some(camera) = crate::dlssfg::camera_now() else { return };
    let m = camera.matrix;
    // Rows: right, up, back, position; forward is minus back (RAGE: z up,
    // heading 0 looks along +y, turning left raises it).
    let f = [-m[2][0] as f64, -m[2][1] as f64, -m[2][2] as f64];
    let len = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt();
    if !(0.5..2.0).contains(&len) {
        return;
    }
    let heading = (-f[0]).atan2(f[1]);
    let pitch = (f[2] / len).clamp(-1.0, 1.0).asin();
    let now = Instant::now();
    let mut s = state();
    let start = *s.start.get_or_insert(now);
    if enabled() {
        if let Some(r) = s.runs.front() {
            let (rh, rp) = (r.heading, r.pitch);
            let rows = [
                [m[0][0] as f64, m[0][1] as f64, m[0][2] as f64],
                [m[1][0] as f64, m[1][1] as f64, m[1][2] as f64],
                [m[2][0] as f64, m[2][1] as f64, m[2][2] as f64],
            ];
            s.shown.push_back((rh, rp, rows, f64::from(camera.fov_degrees).to_radians(), f64::from(camera.aspect)));
            while s.shown.len() > 4 {
                s.shown.pop_front();
            }
        }
    }
    if !measuring() || s.runs.len() < RUNS {
        return;
    }
    let mut ch = [0.0; RUNS];
    let mut cp = [0.0; RUNS];
    let mut age = [0.0; RUNS];
    for k in 0..RUNS {
        ch[k] = s.runs[k].heading;
        cp[k] = s.runs[k].pitch;
        age[k] = now.duration_since(s.runs[k].at).as_secs_f64() * 1e3;
    }
    if let Some((h0, p0, ch0, cp0)) = s.last {
        let dh = wrap(heading - h0);
        let dp = pitch - p0;
        // Only frames where the mouse asked for a turn, and no cut (a jump
        // of more than 20 degrees in a frame).
        let asked = (ch[0] - ch0[0]).abs() + (cp[0] - cp0[0]).abs();
        if asked > 1e-5 && dh.abs() < 0.35 && dp.abs() < 0.35 {
            for k in 0..RUNS {
                s.fits_h[k].add(ch[k] - ch0[k], dh, age[k]);
                s.fits_p[k].add(cp[k] - cp0[k], dp, age[k]);
            }
            s.frames += 1;
        }
    }
    s.last = Some((heading, pitch, ch, cp));
    let t = now.duration_since(start).as_secs_f64();
    if t >= s.report_at {
        s.report_at = t + 5.0;
        if s.frames >= 20 && s.reports < 40 {
            s.reports += 1;
            let best = (0..RUNS)
                .max_by(|&a, &b| s.fits_h[a].result().1.total_cmp(&s.fits_h[b].result().1))
                .unwrap_or(0);
            let line: Vec<String> = (0..RUNS.min(8))
                .map(|k| {
                    let (sh, rh) = s.fits_h[k].result();
                    let (sp, rp) = s.fits_p[k].result();
                    let a = s.fits_h[k].age_ms / s.fits_h[k].n.max(1.0);
                    format!("k{k}: {a:.0} ms h {sh:.2}/{rh:.2} p {sp:.2}/{rp:.2}")
                })
                .collect();
            tracing::info!(
                frames = s.frames,
                best_k = best,
                best_age_ms = s.fits_h[best].age_ms / s.fits_h[best].n.max(1.0),
                fov = camera.fov_degrees,
                "framewarp measure: {}",
                line.join("; ")
            );
            s.fits_h = [Fit::default(); RUNS];
            s.fits_p = [Fit::default(); RUNS];
            s.frames = 0;
        }
    }
}

fn rotate(v: [f64; 3], axis: [f64; 3], angle: f64) -> [f64; 3] {
    let (sn, cs) = angle.sin_cos();
    let d = v[0] * axis[0] + v[1] * axis[1] + v[2] * axis[2];
    let c = [axis[1] * v[2] - axis[2] * v[1], axis[2] * v[0] - axis[0] * v[2], axis[0] * v[1] - axis[1] * v[0]];
    [0, 1, 2].map(|i| v[i] * cs + c[i] * sn + axis[i] * d * (1.0 - cs))
}

/// At the present of the oldest frame dispatched and not yet presented
/// (without frame generation one present a dispatch): the constants the
/// picture layer is drawn through, or None to draw it as it is. Constants:
/// the 3x3 matrix taking a direction of the shown camera's space to the
/// frame's (row vectors, row by row), then the tangents of half the field
/// of view across and up.
/// `draws`: false where frame generation shows the pictures (the frames
/// still move along, unwarped and uncounted here).
pub(crate) fn warp_for_present(draws: bool) -> Option<[f32; 11]> {
    let mut s = state();
    let frame = s.shown.pop_front();
    if frame.is_some() {
        s.prev = s.cur.take();
        s.cur = frame;
    }
    if !enabled() || !draws {
        return None;
    }
    s.presents += 1;
    let frame = frame?;
    turn(s, frame)
}

/// With frame generation: the constants for a picture `t` of the way from
/// the title's frame before to its last (1: the last itself; a generated
/// picture between: its share), its look total that far between theirs.
pub(crate) fn warp_for_picture(t: f64) -> Option<[f32; 11]> {
    let mut s = state();
    if !enabled() {
        return None;
    }
    s.presents += 1;
    if t < 1.0 {
        s.pictures_generated += 1;
    }
    let Some(cur) = s.cur else {
        s.no_frame += 1;
        return None;
    };
    let frame = match s.prev {
        Some(prev) if t < 1.0 => (prev.0 + (cur.0 - prev.0) * t, prev.1 + (cur.1 - prev.1) * t, cur.2, cur.3, cur.4),
        _ => cur,
    };
    turn(s, frame)
}

fn turn(mut s: std::sync::MutexGuard<'static, State>, frame: Shown) -> Option<[f32; 11]> {
    let (fh, fp, rows, fov, aspect) = frame;
    let (ph, pp) = PENDING.get().map_or((0.0, 0.0), |read| read());
    let dh = (s.heading + f64::from(ph) - fh).clamp(-0.12, 0.12);
    let dp = (s.pitch + f64::from(pp) - fp).clamp(-0.12, 0.12);
    let now = Instant::now();
    let age = s.runs.front().map_or(0.0, |r| now.duration_since(r.at).as_secs_f64() * 1e3);
    let report = |s: &mut State| {
        let t = s.start.map_or(0.0, |st| now.duration_since(st).as_secs_f64());
        if t >= s.warp_report_at && s.warp_reports < 200 && s.warped > 0 {
            s.warp_report_at = t + 10.0;
            s.warp_reports += 1;
            tracing::info!(
                warped = s.warped,
                presents = s.presents,
                generated_pictures = s.pictures_generated,
                no_frame = s.no_frame,
                mean_turn_deg = if s.warped > 0 { (s.turn_sum / s.warped as f64).to_degrees() } else { 0.0 },
                mean_look_age_ms = if s.warped > 0 { s.age_sum / s.warped as f64 } else { 0.0 },
                "framewarp: presents warped (the turn the game had not shown yet)"
            );
            s.warped = 0;
            s.presents = 0;
            s.pictures_generated = 0;
            s.no_frame = 0;
            s.turn_sum = 0.0;
            s.age_sum = 0.0;
        }
    };
    if dh.abs() < 2e-5 && dp.abs() < 2e-5 {
        report(&mut s);
        return None; // the mouse still: nothing to warp
    }
    s.warped += 1;
    s.turn_sum += dh.hypot(dp);
    s.age_sum += age;
    report(&mut s);
    drop(s);
    // The shown camera: the frame's turned about the world's up by the
    // heading, then about its own right by the pitch.
    let z = [0.0, 0.0, 1.0];
    let turned = rows.map(|r| rotate(r, z, dh));
    let right = turned[0];
    let new = [right, rotate(turned[1], right, dp), rotate(turned[2], right, dp)];
    // M = new · oldᵀ: a direction of the shown camera's space times M is
    // the same direction in the frame's camera space.
    let mut m = [0.0f32; 9];
    for i in 0..3 {
        for j in 0..3 {
            m[i * 3 + j] = (0..3).map(|k| new[i][k] * rows[j][k]).sum::<f64>() as f32;
        }
    }
    let ty = (fov * 0.5).tan();
    let tx = ty * aspect;
    Some([m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8], tx as f32, ty as f32])
}
