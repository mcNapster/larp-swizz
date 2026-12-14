//! The title's script natives, called from the layer (the Larp Swizz menu's
//! features, `super::features`).
//!
//! Every native handler of the title opens with `cmp dword [rcx+10h], 0`
//! (the argument count) and a `js` to a cold block that, for a negative
//! count, writes the handler's own 64-bit id with `mov r64, imm64`. Reading
//! that id back binds the natives without a table: the way ViceHook
//! (Ethan Aldrich, MIT) binds them, done here over the
//! image's function table (`.pdata`).
//!
//! The features run once per game frame inside a game script thread, the
//! same way ViceHook runs its plugins: `GET_GAME_TIMER`'s handler (which
//! game scripts call every frame) is detoured, and the first call of a new
//! frame from the elected script thread runs [`super::features::tick`]
//! before the handler itself. ViceHook detours `PLAYER_PED_ID`, so the two
//! never share a hook. Many ped and entity flags are keyed by the script
//! thread that set them, so one thread is elected (the one that calls on the
//! most frames over the first 60) and kept until it stops for 90 frames.
//!
//! Natives are only called from inside that tick ([`call`] refuses
//! otherwise): there a game script thread is current, as natives expect.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

/// What a native handler takes: its arguments and room for its result, in
/// 8-byte cells.
#[repr(C)]
struct Context {
    args: *mut u64,
    ret: *mut u64,
    argc: i32,
    retc: i32,
}

type Handler = unsafe extern "C" fn(*mut Context);

/// A game entity handle (a ped, a vehicle, an object): two cells.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Ent {
    pub a: u64,
    pub b: u64,
}

impl Ent {
    pub fn valid(self) -> bool {
        self.a != 0 || self.b != 0
    }
}

/// A position: the script VM's 16-byte vector (the fourth lane unused).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Vec3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z, w: 0.0 }
    }

    pub fn dist(self, o: Vec3) -> f32 {
        let (dx, dy, dz) = (self.x - o.x, self.y - o.y, self.z - o.z);
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

/// One argument of a native.
#[derive(Clone, Copy)]
pub enum A {
    I(i32),
    U(u64),
    F(f32),
    B(bool),
    E(Ent),
    V(Vec3),
}

static NATIVES: OnceLock<HashMap<u64, usize>> = OnceLock::new();
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static TICKING: AtomicBool = AtomicBool::new(false);
static LAST_FRAME: AtomicI64 = AtomicI64::new(-1);
static LAST_MAIN: AtomicI64 = AtomicI64::new(-1);
static TICKS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// This thread is inside the tick: natives may be called.
    static IN_TICK: Cell<bool> = const { Cell::new(false) };
}

/// The election of the script thread the tick runs in.
struct Election {
    chosen: i64,
    chosen_seen: i64,
    start: i64,
    seen: Vec<(i64, i64, i64)>, // thread, frames, last frame
    /// The check of the chosen thread: since which frame, and per thread
    /// the frames it called on (thread, frames, last frame).
    window: i64,
    cover: Vec<(i64, i64, i64)>,
    reports: u32,
}

static ELECTION: Mutex<Election> =
    Mutex::new(Election { chosen: -1, chosen_seen: 0, start: -1, seen: Vec::new(), window: -1, cover: Vec::new(), reports: 0 });
/// Frames a coverage check spans (about 10 s at 30 fps).
const WINDOW: i64 = 300;

const ELECT_FRAMES: i64 = 60;
const LOST_FRAMES: i64 = 90;

const GET_GAME_TIMER: u64 = 0x582C0998B0981713;
const GET_FRAME_COUNT: u64 = 0x030EFF3E882056A7;
const GET_ID_OF_THIS_THREAD: u64 = 0x9410969FAAADA3CB;
/// `GET_GAME_TIMER`'s first instructions in 1.0.2.1: `push rsi; sub rsp, 20h`.
const TIMER_PROLOGUE: [u8; 5] = [0x56, 0x48, 0x83, 0xEC, 0x20];

/// Whether the natives are bound and the tick is in place.
pub fn ready() -> bool {
    ORIGINAL.load(Ordering::Acquire) != 0
}

/// Ticks run so far (the log's check that the tick is alive).
pub fn ticks() -> u64 {
    TICKS.load(Ordering::Relaxed)
}

/// Binds the natives of the image at `base` and puts the tick in place.
/// Before the title runs.
pub fn install(base: usize) {
    if NATIVES.get().is_some() {
        return;
    }
    // SAFETY: `base` is the title's mapped image.
    let found = unsafe { scan(base) };
    let count = found.len();
    let timer = found.get(&GET_GAME_TIMER).copied();
    let _ = NATIVES.set(found);
    let Some(timer) = timer else {
        println!("swizz          natives: {count} bound, GET_GAME_TIMER not found: the menu's game features are off");
        return;
    };
    // SAFETY: the handler's first five bytes are whole instructions without
    // a relative branch (checked against the image by `detour`); the title
    // has not run yet.
    let placed = unsafe { larp_loader::detour(timer, &TIMER_PROLOGUE, &[], hook as *const () as usize, &ORIGINAL) };
    match placed {
        Ok(()) => println!("swizz          natives: {count} bound, tick in GET_GAME_TIMER at {:#x}", timer - base),
        Err(e) => println!("swizz          natives: {count} bound, tick not placed ({e}): the menu's game features are off"),
    }
}

/// Native id to handler, over the image's function table.
///
/// # Safety
/// `base` is a mapped PE image.
unsafe fn scan(base: usize) -> HashMap<u64, usize> {
    let mut out = HashMap::new();
    let mut seen: HashMap<u64, u32> = HashMap::new();
    let rd32 = |at: usize| unsafe { (at as *const u32).read_unaligned() };
    let rd16 = |at: usize| unsafe { (at as *const u16).read_unaligned() };
    let nt = base + rd32(base + 0x3C) as usize;
    if rd32(nt) != 0x4550 {
        return out;
    }
    let sections = rd16(nt + 6) as usize;
    let opt_size = rd16(nt + 20) as usize;
    let opt = nt + 24;
    // PE32+: the data directories start at +112; the exception one is the fourth.
    let pdata_rva = rd32(opt + 112 + 3 * 8) as usize;
    let pdata_size = rd32(opt + 112 + 3 * 8 + 4) as usize;
    let mut text = (0usize, 0usize);
    for i in 0..sections {
        let s = opt + opt_size + i * 40;
        let name = unsafe { std::slice::from_raw_parts(s as *const u8, 8) };
        if name.starts_with(b".text") {
            let va = rd32(s + 12) as usize;
            text = (va, va + rd32(s + 8) as usize);
            break;
        }
    }
    if pdata_rva == 0 || text.1 == 0 {
        return out;
    }
    let byte = |at: usize| unsafe { (at as *const u8).read() };
    for i in 0..pdata_size / 12 {
        let f = base + pdata_rva + i * 12;
        let (begin, end) = (rd32(f) as usize, rd32(f + 4) as usize);
        if begin < text.0 || end > text.1 || end < begin + 0x10 {
            continue;
        }
        let func = base + begin;
        let len = (end - begin).min(0x50);
        let mut o = 0;
        while o + 4 <= len {
            if byte(func + o) != 0x83 || byte(func + o + 1) != 0x79 || byte(func + o + 2) != 0x10 || byte(func + o + 3) != 0 {
                o += 1;
                continue;
            }
            let mut target = None;
            let mut k = o + 4;
            while k < o + 16 && k + 6 <= end - begin {
                if byte(func + k) == 0x78 {
                    target = Some((func + k + 2).wrapping_add_signed(byte(func + k + 1) as i8 as isize));
                    break;
                }
                if byte(func + k) == 0x0F && byte(func + k + 1) == 0x88 {
                    let d = rd32(func + k + 2) as i32 as isize;
                    target = Some((func + k + 6).wrapping_add_signed(d));
                    break;
                }
                k += 1;
            }
            let Some(t) = target.filter(|&t| t >= base + text.0 && t + 24 <= base + text.1) else { break };
            for k in 0..14 {
                let (p, q) = (byte(t + k), byte(t + k + 1));
                if (p == 0x48 || p == 0x49) && (0xB8..=0xBF).contains(&q) {
                    let id = unsafe { ((t + k + 2) as *const u64).read_unaligned() };
                    let n = seen.entry(id).or_insert(0);
                    *n += 1;
                    if *n == 1 {
                        out.insert(id, func);
                    } else {
                        out.remove(&id); // ambiguous: never bound
                    }
                    break;
                }
            }
            break;
        }
    }
    out
}

fn handler(id: u64) -> Option<usize> {
    NATIVES.get()?.get(&id).copied()
}

/// Whether the title has native `id`.
pub fn exists(id: u64) -> bool {
    handler(id).is_some()
}

/// Calls a handler directly (no checks): the tick's own frame and thread reads.
unsafe fn raw(h: usize, args: &mut [u64; 32], argc: i32) -> [u64; 4] {
    let mut ret = [0u64; 4];
    let mut ctx = Context { args: args.as_mut_ptr(), ret: ret.as_mut_ptr(), argc, retc: 4 };
    // SAFETY: a native handler of the title, by the caller.
    unsafe { std::mem::transmute::<usize, Handler>(h)(&mut ctx) };
    ret
}

static WARNED: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// Calls native `id` with `args`; its result cells. Inside the tick only:
/// elsewhere, or for a native the title lacks, nothing is called and the
/// result is zero (logged once per native).
pub fn call(id: u64, args: &[A]) -> [u64; 4] {
    if !IN_TICK.with(Cell::get) {
        warn(id, "called outside the tick: refused");
        return [0; 4];
    }
    let Some(h) = handler(id) else {
        warn(id, "not in this game build");
        return [0; 4];
    };
    let mut cells = [0u64; 32];
    let mut n = 0usize;
    for a in args {
        let mut put = |c: u64| {
            if n < 32 {
                cells[n] = c;
                n += 1;
            }
        };
        match *a {
            A::I(v) => put(v as u32 as u64),
            A::U(v) => put(v),
            A::F(v) => put(v.to_bits() as u64),
            A::B(v) => put(u64::from(v)),
            A::E(e) => {
                put(e.a);
                put(e.b);
            }
            A::V(v) => {
                put(u64::from(v.x.to_bits()) | (u64::from(v.y.to_bits()) << 32));
                put(u64::from(v.z.to_bits()) | (u64::from(v.w.to_bits()) << 32));
            }
        }
    }
    // SAFETY: inside the tick, a game script thread current; the handler
    // reads `n` cells and writes at most four.
    unsafe { raw(h, &mut cells, n as i32) }
}

fn warn(id: u64, what: &str) {
    let mut w = WARNED.lock().unwrap_or_else(|e| e.into_inner());
    if !w.contains(&id) {
        w.push(id);
        println!("swizz          native {id:#018X}: {what}");
    }
}

// The result as each type.
pub fn void(id: u64, args: &[A]) {
    call(id, args);
}
pub fn int(id: u64, args: &[A]) -> i32 {
    call(id, args)[0] as u32 as i32
}
pub fn float(id: u64, args: &[A]) -> f32 {
    f32::from_bits(call(id, args)[0] as u32)
}
pub fn boolean(id: u64, args: &[A]) -> bool {
    call(id, args)[0] & 0xFF != 0
}
pub fn ent(id: u64, args: &[A]) -> Ent {
    let r = call(id, args);
    Ent { a: r[0], b: r[1] }
}
pub fn vec(id: u64, args: &[A]) -> Vec3 {
    let r = call(id, args);
    Vec3 {
        x: f32::from_bits(r[0] as u32),
        y: f32::from_bits((r[0] >> 32) as u32),
        z: f32::from_bits(r[1] as u32),
        w: 0.0,
    }
}

/// `GET_GAME_TIMER` as detoured: the tick, then the handler.
unsafe extern "C" fn hook(ctx: *mut Context) {
    // SAFETY: the title's context for this call.
    let argc = unsafe { (*ctx).argc };
    if argc >= 0 && !IN_TICK.with(Cell::get) && TICKING.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).is_ok() {
        maybe_tick();
        TICKING.store(false, Ordering::Release);
    }
    let original = ORIGINAL.load(Ordering::Acquire);
    // SAFETY: the handler as it was, with the title's context.
    unsafe { std::mem::transmute::<usize, Handler>(original)(ctx) }
}

fn maybe_tick() {
    let (Some(frames), Some(thread_id)) = (handler(GET_FRAME_COUNT), handler(GET_ID_OF_THIS_THREAD)) else { return };
    let mut cells = [0u64; 32];
    // SAFETY: inside a native call of a game script thread; both take no arguments.
    let frame = unsafe { raw(frames, &mut cells, 0) }[0] as u32 as i32 as i64;
    // What is held "this frame" (densities, the game's speed) runs at the
    // first call of each frame, whichever script thread makes it: no single
    // thread runs every frame (thread 7, the busiest, about 45%). The rest,
    // whose flags are keyed by the script thread that set them, runs in the
    // elected thread only.
    if frame != LAST_FRAME.swap(frame, Ordering::Relaxed) {
        run(super::features::frame);
    }
    if frame == LAST_MAIN.load(Ordering::Relaxed) {
        return;
    }
    // SAFETY: as above.
    let thread = unsafe { raw(thread_id, &mut cells, 0) }[0] as u32 as i32 as i64;
    if thread <= 0 || !elected(frame, thread) {
        return;
    }
    LAST_MAIN.store(frame, Ordering::Relaxed);
    TICKS.fetch_add(1, Ordering::Relaxed);
    run(super::features::tick);
}

fn run(f: fn()) {
    IN_TICK.with(|t| t.set(true));
    let result = std::panic::catch_unwind(f);
    IN_TICK.with(|t| t.set(false));
    if result.is_err() {
        println!("swizz          tick panicked: the features are paused for this frame");
    }
}

/// Every thread's share of the frames, so a thread elected while the game
/// loaded that then calls on few frames gives way to one that calls on
/// most (logged; at most once a window).
fn coverage(e: &mut Election, frame: i64, thread: i64) {
    if e.window < 0 {
        e.window = frame;
        e.cover.clear();
    }
    match e.cover.iter_mut().find(|c| c.0 == thread) {
        Some(c) if c.2 != frame => {
            c.1 += 1;
            c.2 = frame;
        }
        Some(_) => {}
        None => e.cover.push((thread, 1, frame)),
    }
    let span = frame - e.window;
    if span < WINDOW {
        return;
    }
    let chosen = e.chosen;
    let mine = e.cover.iter().find(|c| c.0 == chosen).map_or(0, |c| c.1);
    let best = e.cover.iter().copied().max_by_key(|c| c.1).unwrap_or((0, 0, 0));
    if e.reports < 6 {
        e.reports += 1;
        println!(
            "swizz          tick: script thread {chosen} called on {mine} of {span} frames ({} ticks so far); best thread {} on {}",
            TICKS.load(Ordering::Relaxed),
            best.0,
            best.1
        );
    }
    if chosen >= 0 && best.0 != chosen && mine * 2 < span && best.1 * 10 >= span * 8 {
        println!("swizz          tick: moving to script thread {} (calls on {} of {span} frames, {chosen} on {mine})", best.0, best.1);
        e.chosen = best.0;
        e.chosen_seen = frame;
    }
    e.window = frame;
    e.cover.clear();
}

fn elected(frame: i64, thread: i64) -> bool {
    let mut e = ELECTION.lock().unwrap_or_else(|e| e.into_inner());
    if e.chosen >= 0 {
        coverage(&mut e, frame, thread);
        if thread == e.chosen {
            e.chosen_seen = frame;
            return true;
        }
        if frame - e.chosen_seen < LOST_FRAMES {
            return false;
        }
        println!("swizz          script thread {} stopped: electing another", e.chosen);
        e.chosen = -1;
        e.start = -1;
    }
    if e.start < 0 {
        e.start = frame;
        e.seen.clear();
    }
    match e.seen.iter_mut().find(|s| s.0 == thread) {
        Some(s) if s.2 != frame => {
            s.1 += 1;
            s.2 = frame;
        }
        Some(_) => {}
        None => e.seen.push((thread, 1, frame)),
    }
    if frame - e.start < ELECT_FRAMES || e.seen.is_empty() {
        return false;
    }
    let best = *e.seen.iter().max_by(|x, y| x.1.cmp(&y.1).then(y.0.cmp(&x.0))).expect("not empty");
    e.chosen = best.0;
    e.chosen_seen = frame;
    println!(
        "swizz          menu features run in script thread {} (called on {} of {} frames, {} threads seen)",
        best.0,
        best.1,
        frame - e.start,
        e.seen.len()
    );
    e.chosen == thread
}
