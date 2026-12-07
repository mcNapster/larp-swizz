//! Ultrawide output (21:9, 32:9) for the title: the 3D scene at the
//! window's aspect, the interface kept at 16:9 in the middle
//! (`larp_gpu` planes fits a 16:9 plane into a wider window).
//!
//! Turned on by a run whose output (`LARP_RESOLUTION`) is wider than 16:9.
//! The title's code is found by byte signatures, every one checked to match
//! once; any miss leaves the title as it was. What is patched:
//!
//! - its list of display modes: the 3840x2160 entry becomes the output's
//!   size, so the title takes that mode for its window and back buffers
//!   (`larp_hle::settings` already puts the size in its settings and the
//!   interface on its own 4K plane);
//! - the 3D cameras' calls of the aspect getter (the interface keeps its
//!   16:9 one) return the output's aspect;
//! - the factor the camera scales its vertical field of view by over that
//!   aspect is the output's aspect (times `LARP_ULTRAWIDE_FOV`, default 1),
//!   so the vertical field of view stays the 16:9 one and the sides widen;
//! - the title's own fit of the interface's rectangle to 16:9 is skipped,
//!   as the plane is fitted once, in the presenter.
//!
//! Ported from Max200012's cnf-ultrawide (`mods/ultrawide`, GPL-3.0-or-later),
//! whose settings copy and mode patch follow gamingwithhomie/larp PR #182.
//! Not ported: its photo-mode capture aspect, the side bars over fullscreen
//! menus and its map-cursor changes.

use larp_loader::{near_data, patch};

/// One section of the mapped title image: its RVA and size.
#[derive(Clone, Copy)]
struct Section {
    rva: usize,
    size: usize,
}

impl Section {
    fn contains(&self, rva: usize, len: usize) -> bool {
        rva >= self.rva && rva + len <= self.rva + self.size
    }
}

/// The section `name` of the PE image mapped at `base`.
///
/// # Safety
/// `base` is a mapped PE image.
unsafe fn section(base: usize, name: &[u8]) -> Option<Section> {
    // SAFETY: the headers of a mapped image (the caller).
    unsafe {
        let pe = base + (*((base + 0x3c) as *const u32)) as usize;
        if *(pe as *const u32) != 0x4550 {
            return None;
        }
        let count = *((pe + 6) as *const u16) as usize;
        let optional = *((pe + 20) as *const u16) as usize;
        let first = pe + 24 + optional;
        (0..count).find_map(|i| {
            let s = first + i * 40;
            let n = std::slice::from_raw_parts(s as *const u8, 8);
            let len = n.iter().position(|b| *b == 0).unwrap_or(8);
            (&n[..len] == name).then(|| Section {
                rva: *((s + 12) as *const u32) as usize,
                size: *((s + 8) as *const u32) as usize,
            })
        })
    }
}

/// A signature in `"C5 ?? 59"` form: `None` for a wildcard byte.
fn pattern(signature: &str) -> Vec<Option<u8>> {
    signature
        .split_whitespace()
        .map(|b| if b == "??" { None } else { Some(u8::from_str_radix(b, 16).expect("hex byte")) })
        .collect()
}

/// The RVAs in `section` where `signature` matches.
///
/// # Safety
/// `base` is a mapped image and `section` one of its sections.
unsafe fn matches(base: usize, section: Section, signature: &str) -> Vec<usize> {
    let p = pattern(signature);
    // SAFETY: the section's bytes, mapped (the caller).
    let bytes = unsafe { std::slice::from_raw_parts((base + section.rva) as *const u8, section.size) };
    let Some(Some(first)) = p.first().copied() else { return Vec::new() };
    let mut found = Vec::new();
    let mut at = 0;
    while at + p.len() <= bytes.len() {
        let Some(i) = bytes[at..=bytes.len() - p.len()].iter().position(|b| *b == first) else { break };
        let start = at + i;
        if p.iter().zip(&bytes[start..]).all(|(want, have)| want.is_none_or(|w| w == *have)) {
            found.push(section.rva + start);
        }
        at = start + 1;
    }
    found
}

/// The one RVA where `signature` matches, or `None` (logged).
///
/// # Safety
/// As [`matches`].
unsafe fn unique(base: usize, section: Section, signature: &str, what: &str) -> Option<usize> {
    // SAFETY: the caller's.
    let found = unsafe { matches(base, section, signature) };
    if found.len() == 1 {
        Some(found[0])
    } else {
        tracing::warn!("ultrawide: {what} matched {} times (one expected); the title is left as it was", found.len());
        None
    }
}

/// The RVA a rel32 field at `field` aims at (the next instruction's
/// address plus the field, the field the instruction's last four bytes).
///
/// # Safety
/// `field` is inside the image at `base`.
unsafe fn target(base: usize, field: usize) -> usize {
    // SAFETY: the caller's.
    let rel = unsafe { ((base + field) as *const i32).read_unaligned() };
    (field as isize + 4 + rel as isize) as usize
}

fn rel32(from_next: usize, to: usize) -> Option<[u8; 4]> {
    i32::try_from(to as isize - from_next as isize).ok().map(i32::to_le_bytes)
}

const MODES: &str = "80 07 00 00 38 04 00 00 3C 00 00 00 01 00 00 00 00 0A 00 00 A0 05 00 00 3C 00 00 00 01 00 00 00 \
                     00 0F 00 00 70 08 00 00 3C 00 00 00 01 00 00 00";
const ASPECT: &str = "C5 C2 59 0D ?? ?? ?? ?? C5 F2 5E F8 C5 F8 2E 3D ?? ?? ?? ?? 72 25 C5 FA 10 05";
const CAMERAS: [&str; 5] = [
    "E8 ?? ?? ?? ?? C5 7A 10 43 30 C5 F8 28 F8 C5 7A 10 4B 34 C5 BA 59 05",
    "E8 ?? ?? ?? ?? 4C 8B B7 D0 02 00 00 8B 87 B8 03 00 00 C5 F8 28 C8 C5 F2 59 0D",
    "E8 ?? ?? ?? ?? C5 7A 10 4E 70 48 8B 96 68 02 00 00 48 8D BC 24 90 00 00 00 C5 F8 28 F0",
    "E8 ?? ?? ?? ?? 48 8B 86 D0 02 00 00 48 8B 0D ?? ?? ?? ?? C5 FA 10 66 70 C5 FA 10 2D",
    "E8 ?? ?? ?? ?? C5 F8 28 F0 E8 ?? ?? ?? ?? 84 C0 75 15 C5 F8 28 C6 E8 ?? ?? ?? ?? C5 C2 59 0D",
];
const UI_SAFE_AREA: &str = "C5 F2 2A 05 ?? ?? ?? ?? C5 F2 2A 0D ?? ?? ?? ?? C5 FA 5E C1 C5 F8 2E 05 ?? ?? ?? ?? \
                            76 2C C5 FA 10 0D ?? ?? ?? ?? C5 F2 5E C0 C5 FA 10 0D ?? ?? ?? ?? C5 F2 5C D0 \
                            C5 FA 58 C1 C5 FA 11 15 ?? ?? ?? ?? C5 FA 11 05 ?? ?? ?? ?? 48 83 C4 28 5F 5E C3";

/// What was found, before anything is written.
struct Found {
    sdr_mode: usize,
    aspect_operand: usize,
    camera_calls: [usize; 5],
    ui_safe_area_branch: Option<usize>,
}

/// # Safety
/// `base` is the title image, mapped.
unsafe fn find(base: usize) -> Option<Found> {
    // SAFETY: the title image (the caller).
    unsafe {
        let text = section(base, b".text")?;
        let rdata = section(base, b".rdata")?;
        let modes = unique(base, rdata, MODES, "the display modes")?;
        let aspect = unique(base, text, ASPECT, "the camera's aspect operand")?;
        let mut camera_calls = [0; 5];
        for (i, sig) in CAMERAS.iter().enumerate() {
            camera_calls[i] = unique(base, text, sig, "a camera's aspect call")?;
        }
        let aspect_operand = aspect + 4;
        let constant = target(base, aspect_operand);
        if !rdata.contains(constant, 4) || ((base + constant) as *const f32).read_unaligned() != 16.0 / 9.0 {
            tracing::warn!("ultrawide: the camera's aspect operand is not 16:9; the title is left as it was");
            return None;
        }
        let getter = target(base, camera_calls[0] + 1);
        if !text.contains(getter, 9)
            || *((base + getter + 8) as *const u8) != 0xC3
            || camera_calls.iter().any(|c| target(base, c + 1) != getter)
        {
            tracing::warn!("ultrawide: the cameras' aspect getter is not the one expected; the title is left as it was");
            return None;
        }
        let ui_safe_area_branch = match matches(base, text, UI_SAFE_AREA).as_slice() {
            [clamp] if target(base, clamp + 24) == constant && target(base, clamp + 62) + 8 == target(base, clamp + 70) => {
                Some(clamp + 28)
            }
            _ => {
                tracing::warn!("ultrawide: the interface's 16:9 fit was not found; the title may narrow it itself");
                None
            }
        };
        Some(Found { sdr_mode: modes + 32, aspect_operand, camera_calls, ui_safe_area_branch })
    }
}

/// The field-of-view factor over 1 (`LARP_ULTRAWIDE_FOV`, 0.5 to 2).
fn fov_scale() -> f32 {
    std::env::var("LARP_ULTRAWIDE_FOV")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && (0.5..=2.0).contains(v))
        .unwrap_or(1.0)
}

/// Patches the title at `base` (build b99f876b) for this run's output
/// size, if it is wider than 16:9. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    let Some((w, h)) = larp_hle::settings::output_size() else { return };
    if h == 0 || u64::from(w) * 9 * 100 <= u64::from(h) * 16 * 101 {
        return;
    }
    if !blake3_hex.to_ascii_lowercase().starts_with("b99f876b74d4a77f") {
        tracing::warn!("ultrawide: not for this build; the {w}x{h} output is drawn at 16:9");
        return;
    }
    // SAFETY: the title image at `base`, mapped; nothing of it runs yet.
    let Some(found) = (unsafe { find(base) }) else { return };
    let aspect = w as f32 / h as f32;
    let fov = aspect * fov_scale();
    // Our code and data near the image: the cameras' getter (load the
    // output's aspect, return), the aspect at +16, the field-of-view factor
    // at +20.
    let Ok(cave) = near_data(base, 32) else {
        tracing::warn!("ultrawide: no room near the title; the title is left as it was");
        return;
    };
    let rva = |addr: usize| addr - base;
    let cave_rva = rva(cave);
    let Some(load) = rel32(cave_rva + 8, cave_rva + 16) else { return };
    let mut stub = vec![0xC5, 0xFA, 0x10, 0x05];
    stub.extend_from_slice(&load);
    stub.push(0xC3);
    // SAFETY: our block of 32 writable bytes; made executable for the stub.
    unsafe {
        std::ptr::copy_nonoverlapping(stub.as_ptr(), cave as *mut u8, stub.len());
        ((cave + 16) as *mut f32).write_unaligned(aspect);
        ((cave + 20) as *mut f32).write_unaligned(fov);
        let mut old = 0u32;
        if windows_sys::Win32::System::Memory::VirtualProtect(
            cave as *const _,
            32,
            windows_sys::Win32::System::Memory::PAGE_EXECUTE_READWRITE,
            &mut old,
        ) == 0
        {
            tracing::warn!("ultrawide: our stub could not be made executable; the title is left as it was");
            return;
        }
    }

    let mut mode = [0u8; 16];
    mode[0..4].copy_from_slice(&w.to_le_bytes());
    mode[4..8].copy_from_slice(&h.to_le_bytes());
    mode[8..12].copy_from_slice(&60u32.to_le_bytes());
    mode[12..16].copy_from_slice(&1u32.to_le_bytes());
    let stock_mode = [0x00, 0x0F, 0x00, 0x00, 0x70, 0x08, 0x00, 0x00, 0x3C, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00];
    let current = |at: usize| -> [u8; 4] {
        // SAFETY: inside the image (found above).
        unsafe { ((base + at) as *const [u8; 4]).read_unaligned() }
    };

    let mut writes: Vec<(usize, Vec<u8>, Vec<u8>, &str)> = Vec::new();
    writes.push((found.sdr_mode, stock_mode.to_vec(), mode.to_vec(), "display mode"));
    let Some(fov_rel) = rel32(found.aspect_operand + 4, cave_rva + 20) else { return };
    writes.push((found.aspect_operand, current(found.aspect_operand).to_vec(), fov_rel.to_vec(), "field-of-view factor"));
    for call in found.camera_calls {
        let Some(r) = rel32(call + 5, cave_rva) else { return };
        writes.push((call + 1, current(call + 1).to_vec(), r.to_vec(), "camera aspect call"));
    }
    if let Some(branch) = found.ui_safe_area_branch {
        writes.push((branch, vec![0x76, 0x2C], vec![0xEB, 0x2C], "interface 16:9 fit"));
    }
    let mut done = 0;
    for (at, old, new, what) in &writes {
        // SAFETY: bytes of the title found and checked above; it has not run.
        match unsafe { patch(base + at, old, new) } {
            Ok(()) => done += 1,
            Err(e) => tracing::warn!("ultrawide: {what} at title+{at:#x} not patched: {e}"),
        }
    }
    tracing::info!(
        "ultrawide: {w}x{h} (aspect {aspect:.3}, field-of-view factor {fov:.3}): {done} of {} patches in; the interface is drawn at 16:9 in the middle",
        writes.len()
    );
}
