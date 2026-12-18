//! (larp-swizz) Rain beads off: the white droplets the game draws on wet cars, plants, grass and skin.
//!
//! They come from the weathering pass's wet tiles (`PS_TiledWeathering*_WEATHERING_TILETYPE_ID_WET*`,
//! 64 programs in all: plain, decal, skin and non-standard, with and without special features).
//! Each reads the G-buffer, wets it and writes it back. Its last write is the normal target
//! (the table's entry at 0x1c0): the normal, and in the fourth channel `1 - b`, where `b` is the
//! droplet amount the pass gathered for the pixel (`v_sub_f32 s, 1.0, b`, then
//! `v_cndmask_b32 w, 1.0, s, vcc` keeps 1 where the pixel is not wet). The lighting reads that
//! channel, and every droplet comes out as a white dot. Tested on the rain scene: with the channel
//! held at 1 the dots go and the wet sheen, puddles and normals stay; flattening the bead and
//! droplet normals alone changed nothing.
//!
//! `LARP_RAIN_BEADS=off` makes the channel 1 (the subtract becomes `v_fma_f32 s, b, 0, 1.0`): no
//! white beads, but puddles and night road reflections go with them (the player saw it), since
//! ground water is marked the same way. `upright` clears it only where the surface does not face
//! up ([`upright`]). The channel reads as a flag, not an amount: `1 - b/2`, `1 - b/4` and clearing
//! only amounts under a half were tried and the beads looked the same, so there is no half way. The fma takes the subtract's word and
//! the next wait's, which the translation does not need; no branch may land between them.
//!
//! The patch is found by shape, in pixel programs only, and only where every part is there; any
//! other program is left as it is. It enters each program's key through
//! [`super::strips::patches`], so a change translates those 64 programs again and nothing else.

use crate::gfx10::{self, Fields, Operand};
use crate::native::{HwStage, NativeProgram};

/// The normal target's entry in the G-buffer table the wet tiles write through.
const NORMAL_TARGET: i32 = 0x1c0;
const FMA: u32 = 0xd54b_0000; // VOP3 v_fma_f32, word 0 without vdst
const ZERO: u32 = 0x80;
const ONE: u32 = 0xf2;

/// What is asked, read once from `LARP_RAIN_BEADS`: 0 the game's; 1 off (the channel 1);
/// 2 upright (cleared where the surface does not face up, see [`upright`]).
pub fn asked() -> u8 {
    static ASKED: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| mode_of(std::env::var("LARP_RAIN_BEADS").unwrap_or_default().trim().to_ascii_lowercase().as_str()))
}

fn mode_of(v: &str) -> u8 {
    match v {
        "off" | "none" | "0" => 1,
        "upright" => 2,
        _ => 0,
    }
}

/// Every word turning the beads off changes in `native` (its code as stored): byte offset and
/// replacement. Empty for the game's beads, or a program that is not one of the wet tiles.
pub(crate) fn patches(native: &NativeProgram) -> Vec<(usize, u32)> {
    patches_with(native, asked())
}

fn patches_with(native: &NativeProgram, mode: u8) -> Vec<(usize, u32)> {
    if mode == 0 || native.stage != HwStage::Ps {
        return Vec::new();
    }
    let Ok(insns) = gfx10::decode(&native.code) else {
        return Vec::new();
    };
    let Some((sub, wait)) = find(native, &insns) else {
        return Vec::new();
    };
    let w = insns[sub].words[0];
    let (dst, b) = ((w >> 17) & 0xff, 256 + ((w >> 9) & 0xff));
    if mode == 1 {
        // the stretch sub ..= wait rewritten: the fma, then what came between, without the wait
        let mut words = vec![FMA | dst, b | (ZERO << 9) | (ONE << 18)];
        for i in &insns[sub + 1..wait] {
            words.extend(&i.words);
        }
        return place(&insns, sub, wait, words);
    }
    upright(native, &insns, sub, wait).unwrap_or_default()
}

/// The words `words` in place of instructions `first ..= last`, or nothing if they do not fill
/// exactly that room.
fn place(insns: &[gfx10::Instruction], first: usize, last: usize, words: Vec<u32>) -> Vec<(usize, u32)> {
    let start = insns[first].offset;
    if start + 4 * words.len() != insns[last].offset + 4 * insns[last].words.len() {
        return Vec::new();
    }
    words.into_iter().enumerate().map(|(n, word)| (start + 4 * n, word)).collect()
}

/// Upright only: the channel is `1 - b * g`, `g = clamp(4 z - 2)` for the normal's up part z:
/// ground and roofs keep their puddles and wet sheen (z at least 0.75), car sides, backs and
/// most leaves (z at most 0.5) lose the bead mark, slopes between fade. Two fmas in place of the
/// subtract need two words more: the wait after it, and `s_mov_b32 sX, 0x44fff000` that the
/// normal's packing then reads as the third operand of two fmas which carry that very literal
/// already (they read it instead).
fn upright(native: &NativeProgram, insns: &[gfx10::Instruction], sub: usize, wait: usize) -> Option<Vec<(usize, u32)>> {
    let store = (wait + 1..insns.len()).find(|&n| insns[n].name() == Some("image_store"))?;
    let w = insns[sub].words[0];
    let (dst, bsrc) = ((w >> 17) & 0xff, (w >> 9) & 0xff);
    // the packing's constant
    let mov = (store.saturating_sub(60)..store).rev().find(|&n| {
        matches!(*insns[n].words.as_slice(), [m, 0x44ff_f000] if m & 0xff80_ffff == 0xbe80_03ff)
    })?;
    let sx = (insns[mov].words[0] >> 16) & 0x7f;
    let readers: Vec<usize> = (mov + 1..store).filter(|&n| reads_sgpr(&insns[n], sx, native.wave64)).collect();
    let [f1, f2] = readers[..] else { return None };
    for &f in &[f1, f2] {
        let iw = &insns[f].words;
        if !(iw.len() == 3 && iw[0] & 0xffff_ff00 == FMA && (iw[1] >> 18) & 0x1ff == sx && iw[2] == 0x44ff_f000) {
            return None;
        }
    }
    // z: what `v_mul_legacy_f32 t, z, -r clamp` reads
    let mul = (mov.saturating_sub(10)..store).find(|&n| {
        matches!(*insns[n].words.as_slice(), [m0, m1] if m0 & 0xffff_ff00 == 0xd507_8000 && m1 & 0xe000_0000 == 0x4000_0000 && m1 & 0x100 != 0)
    })?;
    let z = (insns[mul].words[1] & 0x1ff) - 256;
    if dst == bsrc || dst == z {
        return None;
    }
    let (lo, hi) = (mul.min(sub), mul.max(sub));
    if (lo..hi).any(|n| super::strips::writes_vgpr(&insns[n], z)) {
        return None;
    }
    let first = mov.min(sub);
    if wait < mov.max(sub) || insns[first..wait].iter().any(|n| matches!(n.encoding, gfx10::Encoding::Sopp) && !droppable(n)) {
        return None;
    }
    let lands = insns.iter().any(|i| {
        matches!(i.fields(native.wave64), Fields::Sopp { imm } if i.name().is_some_and(|n| n == "s_branch" || n.starts_with("s_cbranch"))
            && { let t = i.offset as i64 + 4 + 4 * i64::from(imm as i16); t > insns[first].offset as i64 && t <= insns[wait].offset as i64 })
    });
    if lands {
        return None;
    }
    let literal = |i: &gfx10::Instruction| vec![i.words[0], (i.words[1] & !(0x1ff << 18)) | (0xff << 18), i.words[2]];
    let mut out = Vec::new();
    let mut words = Vec::new();
    for n in first..=wait {
        let i = &insns[n];
        if n == mov || n == wait {
            continue;
        } else if n == sub {
            // g = clamp(4 z - 2) into the channel's register, then 1 - b * g
            words.extend([FMA | 0x8000 | dst, (256 + z) | (0xf6 << 9) | (0xf5 << 18)]);
            words.extend([FMA | dst, (256 + bsrc) | ((256 + dst) << 9) | (ONE << 18) | (1 << 30)]);
        } else if n == f1 || n == f2 {
            words.extend(literal(i));
        } else {
            words.extend(&i.words);
        }
    }
    let placed = place(insns, first, wait, words);
    if placed.is_empty() {
        return None;
    }
    out.extend(placed);
    for &f in &[f1, f2] {
        if f > wait {
            out.extend(literal(&insns[f]).into_iter().enumerate().map(|(k, word)| (insns[f].offset + 4 * k, word)));
        }
    }
    Some(out)
}

/// Whether `i` names scalar register `s` among its sources, by its text (`s0`, or a range from
/// `s[0:`): the encodings leave unused source fields at 0, which reads as s0.
fn reads_sgpr(i: &gfx10::Instruction, s: u32, wave64: bool) -> bool {
    let text = i.text(wave64);
    let sources = text.split_once(' ').map_or("", |(_, rest)| rest.split_once(',').map_or("", |(_, srcs)| srcs));
    let one = format!("s{s}");
    let range = format!("s[{s}:");
    sources.split(|c: char| c == ',' || c == ' ').any(|t| t == one) || sources.contains(&range)
}

fn droppable(i: &gfx10::Instruction) -> bool {
    matches!(i.name(), Some("s_waitcnt" | "s_nop" | "v_nop")) && i.words.len() == 1
}

/// The subtract that makes the normal target's fourth channel and the first droppable word after
/// it: before the store, `v_cndmask_b32 w, 1.0, vS` (one word, vcc) picks the channel, and the last
/// write of S before it is `v_sub_f32 S, 1.0, vB` (one word). Between the subtract and the wait
/// nothing branches (the words there move by one).
fn find(native: &NativeProgram, insns: &[gfx10::Instruction]) -> Option<(usize, usize)> {
    let w64 = native.wave64;
    let mut found = None;
    for (j, i) in insns.iter().enumerate() {
        if i.name() != Some("image_store") || i.words.len() != 2 {
            continue;
        }
        let srsrc = ((i.words[1] >> 16) & 0x1f) * 4;
        let target = insns[j.saturating_sub(48)..j].iter().rev().find_map(|l| match l.fields(w64) {
            Fields::Smem { data: Some(Operand::Scalar { code, dwords: 8 }), offset, .. } if u32::from(code) == srsrc => Some(offset),
            _ => None,
        });
        if target != Some(NORMAL_TARGET) {
            continue;
        }
        let w = ((i.words[1] >> 8) & 0xff) + 3;
        // the cndmask that last writes w before the store: v_cndmask_b32 w, 1.0, vS
        let k = (j.saturating_sub(24)..j).rev().find(|&k| super::strips::writes_vgpr(&insns[k], w))?;
        let &[c] = insns[k].words.as_slice() else { return None };
        if !(c >> 25 == 0x01 && (c >> 17) & 0xff == w && c & 0x1ff == ONE) {
            return None;
        }
        let sv = (c >> 9) & 0xff;
        let sub = (k.saturating_sub(400)..k).rev().find(|&n| super::strips::writes_vgpr(&insns[n], sv))?;
        let &[s] = insns[sub].words.as_slice() else { return None };
        // v_sub_f32 S, 1.0, vB
        if !(s >> 25 == 0x04 && (s >> 17) & 0xff == sv && s & 0x1ff == ONE) {
            return None;
        }
        let wait = (sub + 1..j).find(|&n| droppable(&insns[n]))?;
        if insns[sub..wait].iter().any(|n| matches!(n.encoding, gfx10::Encoding::Sopp) && !droppable(n)) {
            return None;
        }
        if found.replace((sub, wait)).is_some() {
            return None; // more than one: not the shape looked for
        }
    }
    let (sub, wait) = found?;
    // no branch lands inside the stretch
    let (lo, hi) = (insns[sub].offset as i64, insns[wait].offset as i64);
    let lands = insns.iter().any(|i| {
        matches!(i.fields(w64), Fields::Sopp { imm } if i.name().is_some_and(|n| n == "s_branch" || n.starts_with("s_cbranch"))
            && { let t = i.offset as i64 + 4 + 4 * i64::from(imm as i16); t > lo && t <= hi })
    });
    (!lands).then_some((sub, wait))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_read_as_choices() {
        assert_eq!(mode_of("off"), 1);
        assert_eq!(mode_of("upright"), 2);
        assert_eq!(mode_of("game"), 0);
    }
}
