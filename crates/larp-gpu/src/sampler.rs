//! Samplers as the host describes them, from the console's sampler
//! description (`CreateSamplerX`), which names the hardware's sampler
//! fields. (Immediate samplers in shader code come decoded with the
//! translation.)

use windows::Win32::Graphics::Direct3D12::*;

/// Anisotropy forced on the title's smooth samplers (the `anisotropy`
/// option), 0 or 1 none; samplers made from then on take it.
static FORCED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Samplers made with it forced.
static FORCED_MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// (swizz) Bumped at each change of the forced anisotropy: sampler heaps make their slots
/// again when it moves (`crate::descriptor::host::HostHeap`).
static EPOCH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The forced anisotropy's epoch ([`EPOCH`]).
pub(crate) fn epoch() -> u32 {
    EPOCH.load(std::sync::atomic::Ordering::Relaxed)
}

/// Forces anisotropic filtering of `n` (2 to 16; 0 or 1 none) on the smooth
/// samplers the title makes from now on.
pub fn set_anisotropy(n: u32) {
    let n = if n >= 2 { n.min(16) } else { 0 };
    if FORCED.swap(n, std::sync::atomic::Ordering::Relaxed) != n {
        // The heaps' slots made before are made again with it (`epoch`).
        EPOCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        tracing::info!(anisotropy = n, "samplers: anisotropic filtering {}", if n >= 2 { "forced on smooth samplers made from now on" } else { "as the title asks" });
    }
}

/// The menu's line for the option.
pub fn anisotropy_status() -> String {
    let n = FORCED.load(std::sync::atomic::Ordering::Relaxed);
    let made = FORCED_MADE.load(std::sync::atomic::Ordering::Relaxed);
    if n >= 2 { format!("{n}x, on {made} samplers so far (every texture's sampler takes it at its next use).") } else { "As the game asks.".to_owned() }
}

/// The fields both forms share.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fields {
    /// Point 0, bilinear 1, anisotropic point 2, anisotropic bilinear 3.
    mag: u32,
    min: u32,
    /// None 0, point 1, linear 2.
    mip: u32,
    /// Plain 0, minimum 1, maximum 2.
    mode: u32,
    /// Host address modes.
    address: [u32; 3],
    anisotropy: u32,
    /// Host comparison function.
    compare: u32,
    min_lod: f32,
    max_lod: f32,
    bias: f32,
    border: [f32; 4],
}

impl Fields {
    fn host(&self) -> D3D12_SAMPLER_DESC {
        let linear = |f: u32| u32::from(f == 1 || f == 3);
        let aniso = self.mag >= 2 || self.min >= 2;
        // The console compares when the instruction says so, with the
        // sampler's function; the host needs a comparison sampler for that.
        // A sampler given a real test (less ... greater-or-equal) is one;
        // never, always and none are plain samplers.
        const LESS: u32 = 2;
        const GREATER_EQUAL: u32 = 7;
        let compares = (LESS..=GREATER_EQUAL).contains(&self.compare);
        let reduction = match self.mode {
            1 => 2,
            2 => 3,
            _ => u32::from(compares),
        };
        // Anisotropy forced (`set_anisotropy`): on a plain trilinear sampler
        // (smooth in all three, no comparison or min/max), or raised on an
        // anisotropic one. Point samplers (the interface, look-ups) are left.
        let forced = FORCED.load(std::sync::atomic::Ordering::Relaxed);
        let trilinear = self.min == 1 && self.mag == 1 && self.mip == 2;
        let force = forced >= 2 && reduction == 0 && (trilinear || aniso);
        let aniso = aniso || force;
        let anisotropy = if force { self.anisotropy.max(forced) } else { self.anisotropy };
        let filter = if aniso {
            0x55
        } else {
            linear(self.min) << 4 | linear(self.mag) << 2 | u32::from(self.mip == 2)
        };
        if force {
            FORCED_MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER((reduction << 7 | filter) as i32),
            AddressU: D3D12_TEXTURE_ADDRESS_MODE(self.address[0] as i32),
            AddressV: D3D12_TEXTURE_ADDRESS_MODE(self.address[1] as i32),
            AddressW: D3D12_TEXTURE_ADDRESS_MODE(self.address[2] as i32),
            MipLODBias: self.bias,
            MaxAnisotropy: if aniso {
                anisotropy.clamp(1, 16)
            } else {
                1
            },
            ComparisonFunc: D3D12_COMPARISON_FUNC(self.compare.max(1) as i32),
            BorderColor: self.border,
            MinLOD: self.min_lod,
            // Without a mip filter the console samples mip 0 only.
            MaxLOD: if self.mip == 0 {
                self.min_lod
            } else {
                self.max_lod
            },
        }
    }
}

/// The host's level bias for the console description's two, its LOD bias
/// (word 11) and its secondary LOD bias (word 12): their sum, within what
/// the host takes. The second is where the title puts its upscaler's bias
/// (-1.58 at two thirds, -2 at half); left out, every texture under an
/// upscaler was sampled a level or two coarser than the title asks. The
/// second holds -2 to 1.9375 as the console's 6-bit field does; a word that
/// is no number is no bias.
///
/// From larp-frontier 6d88d32 (mythical; GitHub larp 6c72989 by way of
/// larp-xmem 255065e).
fn level_bias(first: f32, second: f32) -> f32 {
    const SECOND: (f32, f32) = (-2.0, 31.0 / 16.0);
    let number = |v: f32| if v.is_finite() { v } else { 0.0 };
    let sum = number(first) + number(second).clamp(SECOND.0, SECOND.1);
    sum.clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX)
}

/// The console's sampler description (27 words): flags, magnification,
/// minification, mip and depth filters, filter mode, three address modes,
/// minimum and maximum LOD, LOD bias, secondary bias, anisotropy, its bias
/// and threshold, comparison, border color, then tuning words.
pub(crate) fn console(words: &[u32; 27]) -> D3D12_SAMPLER_DESC {
    let f = |i: usize| f32::from_bits(words[i]);
    Fields {
        mag: words[1],
        min: words[2],
        mip: words[3],
        mode: words[5],
        address: [words[6], words[7], words[8]],
        min_lod: f(9),
        max_lod: f(10),
        bias: level_bias(f(11), f(12)),
        anisotropy: words[13],
        compare: words[16],
        border: [f(17), f(18), f(19), f(20)],
    }
    .host()
}

#[cfg(test)]
mod bias_tests {
    use super::{console, level_bias};

    fn described(first: f32, second: f32) -> [u32; 27] {
        let mut words = [0u32; 27];
        words[11] = first.to_bits();
        words[12] = second.to_bits();
        words
    }

    #[test]
    fn the_secondary_bias_reaches_the_host_sampler() {
        assert_eq!(console(&described(0.0, -2.0)).MipLODBias, -2.0);
        assert_eq!(console(&described(0.0, -1.585)).MipLODBias, -1.585);
        assert_eq!(console(&described(0.0, 0.0)).MipLODBias, 0.0);
        assert_eq!(console(&described(0.5, 0.0)).MipLODBias, 0.5);
        assert_eq!(console(&described(0.5, -1.5)).MipLODBias, -1.0);
    }

    #[test]
    fn a_bias_stays_within_what_the_hardware_and_the_host_take() {
        assert_eq!(level_bias(0.0, -2.585), -2.0);
        assert_eq!(level_bias(0.0, 3.0), 1.9375);
        assert_eq!(level_bias(-15.0, -2.0), -16.0);
        assert_eq!(level_bias(15.0, 1.0), 15.99);
        assert_eq!(level_bias(f32::NAN, -2.0), -2.0);
        assert_eq!(level_bias(0.5, f32::INFINITY), 0.5);
    }
}
