//! The natives the features use, typed (ids and argument types as in
//! ViceHook's natives.h for 1.0.2.1, the calls as Kerosene, MIT, makes and
//! tested them in game), and a few helpers over them.

use super::natives::{A, Ent, Vec3, boolean, ent, exists as native_exists, float, int, vec, void};

pub mod id {
    pub const PLAYER_PED_ID: u64 = 0x6471F11FF69D8A77;
    pub const GET_FRAME_TIME: u64 = 0xEB31C3C7A18DFDD6;
    pub const DOES_ENTITY_EXIST: u64 = 0xD1F0E9882BD42914;
    pub const IS_ENTITY_A_PED: u64 = 0xD225B15A307E896E;
    pub const IS_ENTITY_A_VEHICLE: u64 = 0xA03313B33C26950B;
    pub const IS_ENTITY_DEAD: u64 = 0x18AFB44582A4E077;
    pub const IS_ENTITY_ON_SCREEN: u64 = 0x272487E09EC3EA2A;
    pub const GET_ENTITY_COORDS: u64 = 0x6C660BB25792A0F9;
    pub const GET_ENTITY_POPULATION_TYPE: u64 = 0x492847A4521D779D;
    pub const SET_ENTITY_AS_MISSION_ENTITY: u64 = 0xF7D1A79123E63D77;
    pub const DELETE_PED: u64 = 0x066C9A3A33F10EBF;
    pub const DELETE_VEHICLE: u64 = 0x73B58F071DF56F62;
    pub const DELETE_ENTITY: u64 = 0x42E65B68B32C7387;
    pub const SET_ENTITY_INVINCIBLE: u64 = 0x3BD903475A3C78C9;
    pub const SET_ENTITY_CAN_BE_DAMAGED: u64 = 0x46F179E0F2F92ADD;
    pub const SET_ENTITY_HEALTH: u64 = 0x742054EA53D89812;
    pub const GET_ENTITY_MAX_HEALTH: u64 = 0x92E8F3C3EA28A89F;
    pub const SET_ENTITY_DISABLE_FIRE: u64 = 0x9D8C4DD8A91F8CA2;
    pub const GET_ENTITY_PROOFS: u64 = 0x05EF7715930F2528;
    pub const GET_PED_NEARBY_PEDS: u64 = 0x8173B594DC070A03;
    pub const GET_PED_NEARBY_VEHICLES: u64 = 0x05DEF27D30079634;
    pub const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D157829F6B52FE;
    pub const GET_PED_IN_VEHICLE_SEAT: u64 = 0x8F49AC9944BF22DD;
    pub const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA35F466854298;
    pub const IS_PED_A_PLAYER: u64 = 0x73934974EDACB3CB;
    pub const GET_PLAYERS_LAST_VEHICLE: u64 = 0xF4F4E615D069188D;
    pub const GET_NUMBER_OF_FIRES_IN_RANGE: u64 = 0x0519E1F7069E8439;
    pub const STOP_FIRE_IN_RANGE: u64 = 0x42BDE8F724C70DB8;
    pub const IS_EXPLOSION_IN_SPHERE: u64 = 0x27D3446F29D227B9;
    pub const REMOVE_PARTICLE_FX_IN_RANGE: u64 = 0x359DC497784A6FA1;
    pub const REMOVE_DECALS_IN_RANGE: u64 = 0xFD6FD4BF7921A605;
    pub const SET_DISABLE_VEHICLE_ENGINE_FIRES: u64 = 0xD4F946A12EB911A0;
    pub const SET_DISABLE_VEHICLE_PETROL_TANK_FIRES: u64 = 0xE64FB50048F67954;
    pub const SET_DISABLE_VEHICLE_PETROL_TANK_DAMAGE: u64 = 0x5DFFE3EBA86A0418;
    pub const SET_VEHICLE_EXPLODES_ON_HIGH_EXPLOSION_DAMAGE: u64 = 0x989E1E5C5BFD6C63;
    /// Named SET_SKIDMARK_RANGE_SCALE in ViceHook's natives.h; read in the
    /// title's code it is GTA V's SET_PARTICLE_FX_BULLET_IMPACT_SCALE.
    pub const SET_PARTICLE_FX_BULLET_IMPACT_SCALE: u64 = 0xF0738B2F5AC37282;
    pub const SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME: u64 = 0x03D84ECC9F9C8B14;
    pub const SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME: u64 = 0x6F1E15F3E06E2BBB;
    pub const SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME: u64 = 0xC729E2B501205689;
    pub const SET_PED_DENSITY_MULTIPLIER_THIS_FRAME: u64 = 0x20E10293D13ADD21;
    pub const SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME: u64 = 0x5E3FC76785AA9EBC;
    pub const SET_AMBIENT_PED_DENSITY_MULTIPLIER_THIS_FRAME: u64 = 0x1DF591DA54F2AAC0;
    pub const CLEAR_PLAYER_WANTED_LEVEL: u64 = 0x6D738559B1B46693;
    pub const SET_DISABLE_PLAYER_WANTED_LEVEL: u64 = 0xC6E004E4798B2EC7;
    pub const SET_MAX_WANTED_LEVEL: u64 = 0x11DC91E6D75B42D3;
    pub const GET_MAX_WANTED_LEVEL: u64 = 0x1D4867B52FB3052E;
    pub const SET_POLICE_IGNORE_PLAYER: u64 = 0x3CDC5451252F7504;
    pub const SET_EVERYONE_IGNORE_PLAYER: u64 = 0x76DA47ADCB9CF589;
    pub const RESTORE_PED_STAMINA: u64 = 0x76405DE098A97F2F;
    pub const SET_PED_CAN_RAGDOLL: u64 = 0xA95AB1D54ED7C88F;
    pub const SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT: u64 = 0x16F545DA2066C11A;
    pub const SET_RAGDOLL_BLOCKING_FLAGS: u64 = 0x988D727BD996A138;
    pub const CLEAR_RAGDOLL_BLOCKING_FLAGS: u64 = 0x302FF5B42792EFE0;
    pub const VI_GET_PED_VITAL_MAX: u64 = 0x9B2B5774602469A3;
    pub const VI_SET_PED_VITAL: u64 = 0xC3357AF4A6E5DEC9;
    pub const SET_VEHICLE_FIXED: u64 = 0x562E51A9867EED7D;
    pub const SET_VEHICLE_ENGINE_HEALTH: u64 = 0x74B9AB107423A466;
    pub const GET_VEHICLE_ENGINE_HEALTH: u64 = 0xBC4DDF7E6F240053;
    pub const SET_VEHICLE_DIRT_LEVEL: u64 = 0x116EA2F58A73CB9F;
    pub const SET_VEHICLE_TYRE_FIXED: u64 = 0xE96DF8FD94B93678;
    pub const SET_CLOCK_TIME: u64 = 0x04D21127C5AD3A60;
    pub const GET_ENTITY_SPEED: u64 = 0x5ACC207E04945AEF;
    pub const SET_VEHICLE_FORWARD_SPEED: u64 = 0x60ED09180606D50B;
    pub const SET_ENTITY_VISIBLE: u64 = 0x37B27ED0E86B4B03;
    pub const PAUSE_CLOCK: u64 = 0x6D40C881B2E5A6F3;
    pub const SET_TIME_SCALE: u64 = 0xAF7AB7A9697D509F;
    pub const SET_GRAVITY_LEVEL: u64 = 0x469B4D7149A5CD26;
    pub const SET_CREATE_RANDOM_COPS: u64 = 0xFDB2AC92EFD1974D;
    pub const SET_ALL_RANDOM_PEDS_FLEE_THIS_FRAME: u64 = 0xD0E214F52A3E6759;
}

/// GTA V's ePopulationType: 7 a mission's own entity.
pub const POP_MISSION: i32 = 7;
/// Kerosene's ragdoll blocking flags (every reason but 1 << 12).
pub const RAGDOLL_BLOCK: i32 = 0x3FFFF & !(1 << 12);
const PROOF_FIRE: i32 = 0x2;

pub fn me() -> Ent {
    ent(id::PLAYER_PED_ID, &[])
}

pub fn exists(e: Ent) -> bool {
    e.valid() && boolean(id::DOES_ENTITY_EXIST, &[A::E(e)])
}

pub fn coords(e: Ent) -> Vec3 {
    vec(id::GET_ENTITY_COORDS, &[A::E(e), A::B(false)])
}

pub fn dead(e: Ent) -> bool {
    boolean(id::IS_ENTITY_DEAD, &[A::E(e)])
}

pub fn on_screen(e: Ent) -> bool {
    boolean(id::IS_ENTITY_ON_SCREEN, &[A::E(e)])
}

pub fn is_ped(e: Ent) -> bool {
    boolean(id::IS_ENTITY_A_PED, &[A::E(e)])
}

pub fn is_vehicle(e: Ent) -> bool {
    boolean(id::IS_ENTITY_A_VEHICLE, &[A::E(e)])
}

pub fn frame_time() -> f32 {
    float(id::GET_FRAME_TIME, &[])
}

/// The vehicle you are in or using, if any.
pub fn my_vehicle(me: Ent) -> Ent {
    ent(id::GET_VEHICLE_PED_IS_USING, &[A::E(me), A::B(false)])
}

pub fn last_vehicle() -> Ent {
    ent(id::GET_PLAYERS_LAST_VEHICLE, &[])
}

pub fn seat(v: Ent, s: i32) -> Ent {
    ent(id::GET_PED_IN_VEHICLE_SEAT, &[A::E(v), A::I(s)])
}

pub fn in_any_vehicle(p: Ent) -> bool {
    boolean(id::IS_PED_IN_ANY_VEHICLE, &[A::E(p), A::B(false), A::B(false), A::B(false)])
}

pub fn mission(e: Ent) -> bool {
    int(id::GET_ENTITY_POPULATION_TYPE, &[A::E(e)]) == POP_MISSION
}

/// Removes `e` (never you); true if it is gone.
pub fn delete(e: Ent, me: Ent) -> bool {
    if !exists(e) {
        return true;
    }
    if e == me {
        return false;
    }
    void(id::SET_ENTITY_AS_MISSION_ENTITY, &[A::E(e), A::B(true), A::B(true)]);
    // The DELETE_* natives take the address of a reference and clear it.
    let mut r = e;
    let at = A::U(&mut r as *mut Ent as u64);
    if is_ped(e) {
        void(id::DELETE_PED, &[at]);
    } else if is_vehicle(e) {
        void(id::DELETE_VEHICLE, &[at]);
    } else {
        void(id::DELETE_ENTITY, &[at]);
    }
    if exists(e) {
        let mut r = e;
        void(id::DELETE_ENTITY, &[A::U(&mut r as *mut Ent as u64)]);
    }
    !exists(e)
}

/// Whether `len` bytes at `p` are readable committed memory.
fn readable(p: u64, len: usize) -> bool {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery};
    if p < 0x10000 || p.checked_add(len as u64).is_none() {
        return false;
    }
    let mut q = p & !0xFFF;
    while q < p + len as u64 {
        // SAFETY: a query of our own address space.
        let mut mi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let got = unsafe { VirtualQuery(q as *const _, &mut mi, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) };
        if got == 0 || mi.State != MEM_COMMIT || mi.Protect & (PAGE_GUARD | PAGE_NOACCESS) != 0 || mi.Protect & 0xEE == 0 {
            return false;
        }
        q += 0x1000;
    }
    true
}

/// GET_PED_NEARBY_PEDS / _VEHICLES write a pointer to the game's own
/// managed array into the buffer's first cell (Kerosene, seen in game
/// 2026-12-02): {type, ?, count, ?, element type, then 16-byte entity
/// references from qword 5}.
fn managed(native: u64, who: Ent, peds: bool, out: &mut Vec<Ent>) {
    let mut buf = [0u64; 8];
    let at = A::U(buf.as_mut_ptr() as u64);
    if peds {
        void(native, &[A::E(who), at, A::I(-1)]);
    } else {
        void(native, &[A::E(who), at]);
    }
    let arr = buf[0];
    if !readable(arr, 0x30) {
        return;
    }
    // SAFETY: readable, checked above.
    let count = unsafe { ((arr + 16) as *const u64).read_unaligned() };
    if count == 0 || count > 512 || !readable(arr + 0x28, count as usize * 16) {
        return;
    }
    for i in 0..count {
        // SAFETY: readable, checked above.
        let e = unsafe { Ent { a: ((arr + 40 + i * 16) as *const u64).read_unaligned(), b: ((arr + 48 + i * 16) as *const u64).read_unaligned() } };
        if e.valid() && !out.contains(&e) {
            out.push(e);
        }
    }
}

/// Peds and vehicles within `r` of you: your own nearby lists, then those
/// of the peds found (`hops` of them), as Kerosene's World gathers them.
pub struct Area {
    pub peds: Vec<Ent>,
    pub vehs: Vec<Ent>,
}

pub fn gather(me: Ent, r: f32, cap: usize, hops: usize) -> Area {
    let mut peds = Vec::new();
    let mut vehs = Vec::new();
    if !exists(me) || !native_exists(id::GET_PED_NEARBY_PEDS) {
        return Area { peds, vehs };
    }
    let c = coords(me);
    managed(id::GET_PED_NEARBY_PEDS, me, true, &mut peds);
    managed(id::GET_PED_NEARBY_VEHICLES, me, false, &mut vehs);
    let mut i = 0;
    while i < peds.len().min(hops) && peds.len() < cap {
        let src = peds[i];
        if exists(src) {
            managed(id::GET_PED_NEARBY_PEDS, src, true, &mut peds);
            managed(id::GET_PED_NEARBY_VEHICLES, src, false, &mut vehs);
        }
        i += 1;
    }
    let mine = my_vehicle(me);
    peds.retain(|&p| p != me && exists(p) && is_ped(p) && !boolean(id::IS_PED_A_PLAYER, &[A::E(p)]) && coords(p).dist(c) <= r);
    vehs.retain(|&v| v != mine && exists(v) && is_vehicle(v) && coords(v).dist(c) <= r);
    peds.truncate(cap);
    vehs.truncate(cap);
    Area { peds, vehs }
}

/// Fire proof already (a script's), by _GET_ENTITY_PROOFS' bit 0x2.
pub fn fire_proof(e: Ent) -> bool {
    int(id::GET_ENTITY_PROOFS, &[A::E(e)]) & PROOF_FIRE != 0
}
