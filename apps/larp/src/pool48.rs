//! (swizz) The title's pool of 48-byte objects, grown from 20,000 entries to
//! 80,000 (`LARP_POOL48=off` leaves it as the title has it).
//!
//! The title keeps 48-byte objects in a fixed pool sized at start from its
//! configuration (20,000 entries). In long, heavy scenes (police chases,
//! many fires and explosions) the pool fills, its allocator hands back
//! nothing, and several threads write through that at title+0x4f3fc13 at
//! once: an access violation, the game gone (seen here on Dec 17, called
//! from `gpupool_record48_rebuild_q`). PengVIn found the same crash (PR
//! 2583: 27 to 99 percent full in seven minutes of a chase) and sized the
//! pool to 80,000 entries at the one place its byte size is worked out;
//! the same mission then stayed at 3 to 15 percent.
//!
//! The site (title+0xcc83ec) reads the entry count from the configuration
//! and multiplies it by 48 (`shl eax, 4` then `lea ebx, [rax + rax*2]`)
//! into the pool's byte size, which is all the title keeps of it. The patch
//! puts 80,000 * 16 in `eax` in place of the read and the shift; the `lea`
//! then gives 80,000 * 48 = 3,840,000 bytes. Both limits hold: the free
//! list's 17-bit index (80,000 < 131,072) and the pool maker's 0x5fffff
//! bytes (3,840,000 < 6,291,455).

/// The title's bytes at the site: `mov eax, [rax+0x18]`; `shl eax, 4`.
const SITE_AT: usize = 0xcc_83ec;
const SITE: [u8; 6] = [0x8b, 0x40, 0x18, 0xc1, 0xe0, 0x04];
/// Entries in the grown pool.
const ENTRIES: u32 = 80_000;
const _: () = assert!(ENTRIES < 1 << 17 && ENTRIES as u64 * 48 <= 0x5f_ffff);
/// `mov eax, ENTRIES * 16`; `nop`.
const GROWN: [u8; 6] = {
    let v = (ENTRIES * 16).to_le_bytes();
    [0xb8, v[0], v[1], v[2], v[3], 0x90]
};

/// Grows the pool in the title image of `size` bytes at `base`, unless
/// `LARP_POOL48=off`. Call before the title runs.
pub fn install(base: usize, size: usize) {
    let mode = std::env::var("LARP_POOL48").unwrap_or_default();
    if matches!(mode.trim().to_ascii_lowercase().as_str(), "off" | "0") {
        tracing::info!("title patch: the 48-byte object pool left at the title's size (LARP_POOL48=off)");
        return;
    }
    if SITE_AT + SITE.len() > size {
        tracing::warn!("title patch: 48-byte object pool not grown: the image is too small (another build?)");
        return;
    }
    // SAFETY: inside the mapped image (checked against its size); two whole
    // instructions of the title's, compared by `patch`, replaced by two
    // whole instructions of the same length; no title code runs yet.
    match unsafe { larp_loader::patch(base + SITE_AT, &SITE, &GROWN) } {
        Ok(()) => tracing::info!(
            entries = ENTRIES,
            "title patch: the 48-byte object pool grown from the title's 20,000 entries (heavy scenes crashed at title+0x4f3fc13 when it filled; LARP_POOL48=off leaves it)"
        ),
        Err(e) => tracing::warn!("title patch: 48-byte object pool not grown: title+{SITE_AT:#x}: {e} (another build?)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_is_eighty_thousand_entries_of_48_bytes() {
        let eax = u32::from_le_bytes([GROWN[1], GROWN[2], GROWN[3], GROWN[4]]);
        assert_eq!(eax * 3, 80_000 * 48);
        assert_eq!(GROWN.len(), SITE.len());
    }
}
