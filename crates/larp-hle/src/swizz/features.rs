//! What the Larp Swizz pages do, once per game frame inside a game script
//! thread (`super::natives`). Ported from Kerosene (MIT, by ACDevkit and the
//! Kerosene contributors) and our own fire work on it (`mods/kerosene`), and
//! grown here.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use super::game::{self, Area, id};
use super::natives::{A, Ent, Vec3, boolean, float, int, void};
use super::pages;

#[derive(Default)]
struct State {
    start: Option<Instant>,
    prev: HashMap<&'static str, usize>,
    next: HashMap<&'static str, f64>,
    /// Cars told not to burn, and whether each was fire proof already.
    fireproof: Vec<(Ent, bool)>,
    unchained: Vec<Ent>,
    /// Wrecks and bodies off screen, since when.
    unseen: Vec<(Ent, f64)>,
    /// Fire time limit: 20 m squares, when each started burning and whether it was put out.
    burning: HashMap<(i32, i32), (f64, bool)>,
    /// Fire guard: the smoothed game frame time and since when it is over the target.
    guard_avg: f32,
    guard_over: Option<f64>,
    guard_last: f64,
    saved_max_wanted: Option<i32>,
    ragdoll_held: Option<Ent>,
    slowed: bool,
    car_god: Option<Ent>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn on(v: &HashMap<&'static str, usize>, k: &str) -> bool {
    v.get(k).copied().unwrap_or(0) == 1
}
fn at(v: &HashMap<&'static str, usize>, k: &str) -> usize {
    v.get(k).copied().unwrap_or(0)
}

/// Once per game frame.
pub fn tick() {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = guard.get_or_insert_with(State::default);
    let now = s.start.get_or_insert_with(Instant::now).elapsed().as_secs_f64();
    let v = pages::snapshot();
    let me = game::me();
    if !game::exists(me) {
        return;
    }
    let mut notes = Vec::new();
    switched_off(s, &v, me);
    for action in pages::take_actions() {
        notes.push(run(s, action, me));
    }
    every_frame(s, &v, me);
    if due(s, "half", now, 0.5) {
        half_second(s, &v, me, now);
    }
    if due(s, "second", now, 1.0) {
        each_second(s, &v, me, now);
    }
    s.prev = v;
    drop(guard);
    for n in notes {
        pages::tell(n);
    }
}

/// Whether the `name` timer has run out (and starts it again).
fn due(s: &mut State, name: &'static str, now: f64, every: f64) -> bool {
    let next = s.next.entry(name).or_insert(0.0);
    if now < *next {
        return false;
    }
    *next = now + every;
    true
}

/// What a switch turned off hands back.
fn switched_off(s: &mut State, v: &HashMap<&'static str, usize>, me: Ent) {
    let was = |k: &str| s.prev.get(k).copied().unwrap_or(0);
    let off = |k: &str| was(k) != 0 && at(v, k) == 0;
    if off("god") {
        void(id::SET_ENTITY_INVINCIBLE, &[A::E(me), A::B(false)]);
        void(id::SET_ENTITY_CAN_BE_DAMAGED, &[A::E(me), A::B(true)]);
    }
    if off("never_wanted") {
        void(id::SET_DISABLE_PLAYER_WANTED_LEVEL, &[A::E(me), A::B(false)]);
        let max = s.saved_max_wanted.take().filter(|&m| m > 0).unwrap_or(5);
        void(id::SET_MAX_WANTED_LEVEL, &[A::I(max)]);
    }
    if off("invisible") {
        void(id::SET_ENTITY_VISIBLE, &[A::E(me), A::B(true)]);
    }
    if off("police_ignore") {
        void(id::SET_POLICE_IGNORE_PLAYER, &[A::E(me), A::B(false)]);
    }
    if off("everyone_ignore") {
        void(id::SET_EVERYONE_IGNORE_PLAYER, &[A::E(me), A::B(false)]);
    }
    if off("no_ragdoll") {
        if let Some(p) = s.ragdoll_held.take().filter(|&p| game::exists(p)) {
            let_go(p);
        }
    }
    if off("no_car_fires") {
        for (c, was_proof) in std::mem::take(&mut s.fireproof) {
            if game::exists(c) {
                car_fires(c, false, !was_proof);
            }
        }
    }
    if off("no_chain") {
        for c in std::mem::take(&mut s.unchained) {
            if game::exists(c) {
                void(id::SET_VEHICLE_EXPLODES_ON_HIGH_EXPLOSION_DAMAGE, &[A::E(c), A::B(true)]);
            }
        }
    }
    if off("impact_size") {
        void(id::SET_PARTICLE_FX_BULLET_IMPACT_SCALE, &[A::F(1.0)]);
    }
    if off("freeze_clock") {
        void(id::PAUSE_CLOCK, &[A::B(false), A::B(false)]);
    }
    if off("gravity") {
        void(id::SET_GRAVITY_LEVEL, &[A::I(0)]);
    }
    if off("no_cops") {
        void(id::SET_CREATE_RANDOM_COPS, &[A::B(true)]);
    }
    if off("car_god") {
        if let Some(c) = s.car_god.take().filter(|&c| game::exists(c)) {
            void(id::SET_ENTITY_INVINCIBLE, &[A::E(c), A::B(false)]);
            void(id::SET_ENTITY_CAN_BE_DAMAGED, &[A::E(c), A::B(true)]);
        }
    }
    if off("wreck_cleanup") {
        s.unseen.clear();
    }
    if off("fire_time") {
        s.burning.clear();
    }
    // Changed (not only off): applied once.
    if at(v, "gravity") != was("gravity") {
        void(id::SET_GRAVITY_LEVEL, &[A::I(at(v, "gravity") as i32)]);
    }
    if at(v, "freeze_clock") != was("freeze_clock") && on(v, "freeze_clock") {
        void(id::PAUSE_CLOCK, &[A::B(true), A::B(false)]);
    }
    if on(v, "never_wanted") && was("never_wanted") == 0 {
        s.saved_max_wanted = Some(int(id::GET_MAX_WANTED_LEVEL, &[]));
        void(id::SET_MAX_WANTED_LEVEL, &[A::I(0)]);
        void(id::CLEAR_PLAYER_WANTED_LEVEL, &[A::E(me)]);
    }
}

fn let_go(p: Ent) {
    void(id::SET_PED_CAN_RAGDOLL, &[A::E(p), A::B(true)]);
    void(id::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT, &[A::E(p), A::B(true)]);
    void(id::CLEAR_RAGDOLL_BLOCKING_FLAGS, &[A::E(p), A::U(game::RAGDOLL_BLOCK as u32 as u64)]);
}

fn car_fires(c: Ent, off: bool, proof: bool) {
    void(id::SET_DISABLE_VEHICLE_ENGINE_FIRES, &[A::E(c), A::B(off)]);
    void(id::SET_DISABLE_VEHICLE_PETROL_TANK_FIRES, &[A::E(c), A::B(off)]);
    void(id::SET_DISABLE_VEHICLE_PETROL_TANK_DAMAGE, &[A::E(c), A::B(off)]);
    if proof {
        void(id::SET_ENTITY_DISABLE_FIRE, &[A::E(c), A::B(off)]);
    }
}

/// Every game frame, in whichever script thread calls first: what the game
/// holds for one frame only.
pub fn frame() {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = guard.get_or_insert_with(State::default);
    let v = pages::snapshot();
    let me = game::me();
    if !game::exists(me) {
        return;
    }
    let scale = [1.0f32, 0.75, 0.5, 0.25][at(&v, "time_scale").min(3)];
    if at(&v, "time_scale") != 0 {
        void(id::SET_TIME_SCALE, &[A::F(scale)]);
        s.slowed = true;
    } else if s.slowed {
        void(id::SET_TIME_SCALE, &[A::F(1.0)]);
        s.slowed = false;
    }
    let t = at(&v, "traffic");
    if t != 0 {
        let d = pages::DENSITY_VALUES[t.min(6)];
        void(id::SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME, &[A::F(d)]);
        void(id::SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME, &[A::F(d)]);
        void(id::SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME, &[A::F(d)]);
    }
    let p = at(&v, "peds");
    if p != 0 {
        let d = pages::DENSITY_VALUES[p.min(6)];
        void(id::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME, &[A::F(d)]);
        void(id::SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME, &[A::F(d)]);
        void(id::SET_AMBIENT_PED_DENSITY_MULTIPLIER_THIS_FRAME, &[A::F(d)]);
    }
    if on(&v, "peds_flee") {
        void(id::SET_ALL_RANDOM_PEDS_FLEE_THIS_FRAME, &[A::E(me)]);
    }
    // Fire guard: the game's frame time, smoothed over about half a second.
    let target = [0.0f32, 30.0, 40.0, 50.0, 60.0][at(&v, "fire_guard").min(4)];
    if target > 0.0 {
        let dt = game::frame_time();
        if dt > 0.0 && dt < 1.0 {
            s.guard_avg = if s.guard_avg == 0.0 { dt } else { s.guard_avg * 0.95 + dt * 0.05 };
        }
    }
}

fn every_frame(s: &mut State, v: &HashMap<&'static str, usize>, me: Ent) {
    if on(v, "never_wanted") {
        void(id::CLEAR_PLAYER_WANTED_LEVEL, &[A::E(me)]);
        void(id::SET_DISABLE_PLAYER_WANTED_LEVEL, &[A::E(me), A::B(true)]);
    }
    if on(v, "no_ragdoll") {
        if s.ragdoll_held != Some(me) {
            if let Some(old) = s.ragdoll_held.filter(|&o| game::exists(o)) {
                let_go(old);
            }
            s.ragdoll_held = Some(me);
        }
        void(id::SET_PED_CAN_RAGDOLL, &[A::E(me), A::B(false)]);
        void(id::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT, &[A::E(me), A::B(false)]);
        void(id::SET_RAGDOLL_BLOCKING_FLAGS, &[A::E(me), A::I(game::RAGDOLL_BLOCK)]);
    }
}

fn half_second(s: &mut State, v: &HashMap<&'static str, usize>, me: Ent, now: f64) {
    if on(v, "god") {
        void(id::SET_ENTITY_INVINCIBLE, &[A::E(me), A::B(true)]);
        void(id::SET_ENTITY_CAN_BE_DAMAGED, &[A::E(me), A::B(false)]);
    }
    if on(v, "police_ignore") {
        void(id::SET_POLICE_IGNORE_PLAYER, &[A::E(me), A::B(true)]);
    }
    if on(v, "everyone_ignore") {
        void(id::SET_EVERYONE_IGNORE_PLAYER, &[A::E(me), A::B(true)]);
    }
    if on(v, "never_wanted") {
        void(id::SET_MAX_WANTED_LEVEL, &[A::I(0)]);
    }
    if on(v, "invisible") {
        void(id::SET_ENTITY_VISIBLE, &[A::E(me), A::B(false)]);
    }
    if on(v, "stamina") {
        void(id::RESTORE_PED_STAMINA, &[A::E(me), A::F(100.0)]);
    }
    let car = game::my_vehicle(me);
    if on(v, "car_god") && game::exists(car) {
        void(id::SET_ENTITY_INVINCIBLE, &[A::E(car), A::B(true)]);
        void(id::SET_ENTITY_CAN_BE_DAMAGED, &[A::E(car), A::B(false)]);
        car_fires(car, true, false);
        if let Some(old) = s.car_god.filter(|&o| o != car && game::exists(o)) {
            void(id::SET_ENTITY_INVINCIBLE, &[A::E(old), A::B(false)]);
            void(id::SET_ENTITY_CAN_BE_DAMAGED, &[A::E(old), A::B(true)]);
        }
        s.car_god = Some(car);
    }
    let c = game::coords(me);
    let limit = [0, 5, 10, 20, 40][at(v, "fire_limit").min(4)];
    if limit > 0 {
        limit_fires(c, limit);
    }
    let secs = [0.0, 5.0, 10.0, 15.0, 20.0, 30.0][at(v, "fire_time").min(5)];
    if secs > 0.0 {
        time_fires(s, c, now, secs);
    }
    let target = [0.0f32, 30.0, 40.0, 50.0, 60.0][at(v, "fire_guard").min(4)];
    if target > 0.0 && s.guard_avg > 0.0 {
        let fps = 1.0 / s.guard_avg;
        if fps < target {
            let since = *s.guard_over.get_or_insert(now);
            if now - since >= 2.0 && now - s.guard_last >= 3.0 {
                s.guard_last = now;
                guard(c, fps, target);
            }
        } else {
            s.guard_over = None;
        }
    }
}

fn each_second(s: &mut State, v: &HashMap<&'static str, usize>, me: Ent, now: f64) {
    let need_area = on(v, "no_car_fires") || on(v, "no_chain") || at(v, "wreck_cleanup") != 0;
    let area = if need_area { game::gather(me, 120.0, 160, 20) } else { Area { peds: Vec::new(), vehs: Vec::new() } };
    let c = game::coords(me);
    let car = game::my_vehicle(me);
    if on(v, "no_car_fires") {
        let mut added = 0;
        let mut cars: Vec<Ent> = area.vehs.iter().copied().filter(|&x| game::coords(x).dist(c) <= 100.0).collect();
        if car.valid() {
            cars.push(car);
        }
        for x in cars {
            if s.fireproof.iter().any(|f| f.0 == x) || !game::exists(x) {
                continue;
            }
            let was = game::fire_proof(x);
            car_fires(x, true, !was);
            s.fireproof.push((x, was));
            added += 1;
        }
        s.fireproof.retain(|f| game::exists(f.0));
        if added > 0 {
            println!("swizz          no car fires: {added} more, {} in all", s.fireproof.len());
        }
    }
    if on(v, "no_chain") {
        for &x in area.vehs.iter().chain(std::iter::once(&car)) {
            if x.valid() && !s.unchained.contains(&x) && game::coords(x).dist(c) <= 100.0 {
                void(id::SET_VEHICLE_EXPLODES_ON_HIGH_EXPLOSION_DAMAGE, &[A::E(x), A::B(false)]);
                s.unchained.push(x);
            }
        }
        s.unchained.retain(|&x| game::exists(x));
    }
    let wait = [0.0, 5.0, 10.0, 20.0, 30.0][at(v, "wreck_cleanup").min(4)];
    if wait > 0.0 {
        wreck_cleanup(s, &area, me, c, now, wait);
    }
    let impact = [1.0f32, 0.75, 0.5, 0.25][at(v, "impact_size").min(3)];
    if at(v, "impact_size") != 0 {
        void(id::SET_PARTICLE_FX_BULLET_IMPACT_SCALE, &[A::F(impact)]);
    }
    if on(v, "no_cops") {
        void(id::SET_CREATE_RANDOM_COPS, &[A::B(false)]);
    }
    if game::exists(car) {
        if on(v, "auto_repair") && float(id::GET_VEHICLE_ENGINE_HEALTH, &[A::E(car)]) < 990.0 {
            repair(car);
        }
        if on(v, "keep_clean") {
            void(id::SET_VEHICLE_DIRT_LEVEL, &[A::E(car), A::F(0.0)]);
        }
    }
}

fn repair(car: Ent) {
    void(id::SET_VEHICLE_FIXED, &[A::E(car)]);
    void(id::SET_VEHICLE_ENGINE_HEALTH, &[A::E(car), A::F(1000.0)]);
    for t in 0..8 {
        void(id::SET_VEHICLE_TYRE_FIXED, &[A::E(car), A::I(t)]);
    }
    void(id::SET_VEHICLE_DIRT_LEVEL, &[A::E(car), A::F(0.0)]);
}

fn fires(c: Vec3, r: f32) -> i32 {
    int(id::GET_NUMBER_OF_FIRES_IN_RANGE, &[A::V(c), A::F(r)])
}

fn stop(c: Vec3, r: f32) {
    void(id::STOP_FIRE_IN_RANGE, &[A::V(c), A::F(r)]);
}

/// Fires within 100 m past `limit` are put out, the farthest first: the
/// game puts fires out only inside a sphere, so rings of spheres around you
/// are counted from the outer ring in.
fn limit_fires(c: Vec3, limit: i32) {
    let mut n = fires(c, 100.0);
    if n <= limit {
        return;
    }
    let before = n;
    let rings = [80.0f32, 55.0, 32.0, 14.0];
    let probe = [24.0f32, 20.0, 14.0, 9.0];
    'out: for r in 0..4 {
        for k in 0..8 {
            if n <= limit {
                break 'out;
            }
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let p = Vec3::new(c.x + rings[r] * a.cos(), c.y + rings[r] * a.sin(), c.z);
            if fires(p, probe[r]) > 0 {
                stop(p, probe[r]);
                n = fires(c, 100.0);
            }
        }
    }
    if n > limit {
        stop(c, 8.0);
        n = fires(c, 100.0);
    }
    println!("swizz          fire limit {limit}: {before} fires within 100 m, {n} after");
}

/// The ground in 20 m squares fixed to the map: a square's clock starts at
/// its first fire or explosion; at the limit its fire is put out (the game
/// fades its flames and smoke as a fire burning out), 15 s later
/// what is left there is cleared.
fn time_fires(s: &mut State, c: Vec3, now: f64, limit: f64) {
    const CELL: f32 = 20.0;
    const WATCH: f32 = 80.0;
    let reach = CELL * 0.7072;
    let (x0, x1) = (((c.x - WATCH) / CELL).floor() as i32, ((c.x + WATCH) / CELL).floor() as i32);
    let (y0, y1) = (((c.y - WATCH) / CELL).floor() as i32, ((c.y + WATCH) / CELL).floor() as i32);
    let mut put_out = 0;
    for x in x0..=x1 {
        for y in y0..=y1 {
            let p = Vec3::new((x as f32 + 0.5) * CELL, (y as f32 + 0.5) * CELL, c.z);
            match s.burning.get(&(x, y)).copied() {
                None => {
                    let burning = fires(p, reach) > 0 || boolean(id::IS_EXPLOSION_IN_SPHERE, &[A::I(-1), A::V(p), A::F(reach)]);
                    if burning {
                        s.burning.insert((x, y), (now, false));
                    }
                }
                Some((since, false)) if now - since >= limit => {
                    stop(p, reach);
                    s.burning.insert((x, y), (since, true));
                    put_out += 1;
                }
                Some((since, true)) if now - since >= limit + 15.0 => {
                    stop(p, reach);
                    void(id::REMOVE_PARTICLE_FX_IN_RANGE, &[A::V(p), A::F(reach)]);
                    s.burning.remove(&(x, y));
                }
                _ => {}
            }
        }
    }
    s.burning.retain(|_, b| now - b.0 <= limit + 75.0);
    if put_out > 0 {
        println!("swizz          fire time limit {limit:.0} s: {put_out} square(s) put out");
    }
}

/// The fire guard acting: everything burning past 30 m is put out and its
/// smoke and scorch marks cleared, on rings of spheres that never reach
/// within 30 m of you.
fn guard(c: Vec3, fps: f32, target: f32) {
    let before = fires(c, 120.0);
    let rings = [(105.0f32, 22.0f32, 16), (80.0, 20.0, 14), (58.0, 16.0, 12), (42.0, 11.0, 12)];
    for (r, probe, n) in rings {
        for k in 0..n {
            let a = k as f32 * std::f32::consts::TAU / n as f32;
            let p = Vec3::new(c.x + r * a.cos(), c.y + r * a.sin(), c.z);
            stop(p, probe);
            void(id::REMOVE_DECALS_IN_RANGE, &[A::V(p), A::F(probe)]);
            // Put out, flames and smoke fade by themselves; only far away
            // (where a cut is not seen) are they removed at once.
            if r >= 80.0 {
                void(id::REMOVE_PARTICLE_FX_IN_RANGE, &[A::V(p), A::F(probe)]);
            }
        }
    }
    let after = fires(c, 120.0);
    println!("swizz          fire guard: {fps:.0} fps under {target:.0} for 2 s: fires within 120 m {before} -> {after}, smoke past 30 m cleared");
}

fn wreck_cleanup(s: &mut State, area: &Area, me: Ent, c: Vec3, now: f64, wait: f64) {
    let mine = game::my_vehicle(me);
    let last = game::last_vehicle();
    let yours = |p: Ent| p == me;
    let mut dead = Vec::new();
    for &x in &area.vehs {
        if x == mine || x == last || !game::dead(x) || game::mission(x) {
            continue;
        }
        if (-1..3).any(|seat| {
            let o = game::seat(x, seat);
            o.valid() && yours(o)
        }) {
            continue;
        }
        dead.push(x);
    }
    for &p in &area.peds {
        if game::dead(p) && !game::mission(p) && !game::in_any_vehicle(p) {
            dead.push(p);
        }
    }
    let mut next = Vec::new();
    let mut removed = 0;
    for e in dead.iter().copied() {
        let d = game::coords(e).dist(c);
        if !(10.0..=120.0).contains(&d) || game::on_screen(e) {
            continue; // its clock starts again
        }
        let since = s.unseen.iter().find(|u| u.0 == e).map_or(now, |u| u.1);
        if now - since >= wait {
            if game::delete(e, me) {
                removed += 1;
            }
        } else {
            next.push((e, since));
        }
    }
    s.unseen = next;
    if removed > 0 {
        println!("swizz          wreck cleanup {wait:.0} s: {removed} removed ({} dead 10-120 m, {} waiting)", dead.len(), s.unseen.len());
    }
}

/// An action from the menu; the line it leaves.
fn run(_s: &mut State, action: &str, me: Ent) -> String {
    let c = game::coords(me);
    match action {
        "reload_bindings" => match crate::modules::gameinput::mnk::reload() {
            Ok(()) => "bindings.ini read again: your keys, sensitivity and native actions apply now.".to_owned(),
            Err(e) => format!("bindings.ini not taken, the keys stay as they were: {e}"),
        },
        "clear_fire" => {
            let before = fires(c, 120.0);
            stop(c, 120.0);
            void(id::REMOVE_PARTICLE_FX_IN_RANGE, &[A::V(c), A::F(120.0)]);
            void(id::REMOVE_DECALS_IN_RANGE, &[A::V(c), A::F(120.0)]);
            format!("Clear Fire Now: {before} fires within 120 m put out, smoke and scorch marks cleared ({} left).", fires(c, 120.0))
        }
        "heal" => {
            let max = int(id::GET_ENTITY_MAX_HEALTH, &[A::E(me), A::B(false)]);
            void(id::SET_ENTITY_HEALTH, &[A::E(me), A::I(max), A::E(Ent::default()), A::B(false), A::B(false)]);
            for i in 0..6 {
                let m = float(id::VI_GET_PED_VITAL_MAX, &[A::E(me), A::I(i)]);
                if m > 0.0 {
                    void(id::VI_SET_PED_VITAL, &[A::E(me), A::F(m), A::I(i)]);
                }
            }
            "Healed: full health and vitals.".to_owned()
        }
        "boost" | "stop_car" => {
            let car = game::my_vehicle(me);
            if !game::exists(car) {
                return "Not in a vehicle.".to_owned();
            }
            let speed = if action == "boost" { float(id::GET_ENTITY_SPEED, &[A::E(car)]) + 15.0 } else { 0.0 };
            void(id::SET_VEHICLE_FORWARD_SPEED, &[A::E(car), A::F(speed), A::B(false)]);
            if action == "boost" { format!("Boost: {:.0} km/h.", speed * 3.6) } else { "Stopped.".to_owned() }
        }
        "clear_wanted" => {
            void(id::CLEAR_PLAYER_WANTED_LEVEL, &[A::E(me)]);
            "Wanted level cleared.".to_owned()
        }
        "fix_car" => {
            let car = game::my_vehicle(me);
            if game::exists(car) {
                repair(car);
                "Vehicle repaired.".to_owned()
            } else {
                "Not in a vehicle.".to_owned()
            }
        }
        "morning" | "noon" | "sunset" | "midnight" => {
            let h = match action {
                "morning" => 7,
                "noon" => 12,
                "sunset" => 19,
                _ => 0,
            };
            void(id::SET_CLOCK_TIME, &[A::I(h), A::I(0), A::I(0), A::B(false)]);
            format!("Clock set to {h:02}:00.")
        }
        "clear_area" => {
            let area = game::gather(me, 60.0, 400, 20);
            let mine = game::my_vehicle(me);
            let last = game::last_vehicle();
            let mut kept_vehs = Vec::new();
            let (mut peds, mut vehs, mut kept) = (0, 0, 0);
            for &x in &area.vehs {
                let rides_with_me = (-1..3).any(|seat| game::seat(x, seat) == me);
                if x == mine || x == last || game::mission(x) || rides_with_me {
                    kept_vehs.push(x);
                }
            }
            for &p in &area.peds {
                let in_kept = kept_vehs.iter().any(|&k| (-1..3).any(|seat| game::seat(k, seat) == p));
                if game::mission(p) || in_kept {
                    kept += 1;
                    continue;
                }
                if game::delete(p, me) {
                    peds += 1;
                }
            }
            for &x in &area.vehs {
                if kept_vehs.contains(&x) {
                    kept += 1;
                    continue;
                }
                if game::delete(x, me) {
                    vehs += 1;
                }
            }
            format!("Clear Area 60 m: {peds} peds and {vehs} vehicles removed, {kept} kept.")
        }
        other => format!("Unknown action {other}."),
    }
}
