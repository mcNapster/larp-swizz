//! The console's audio DSP (`chad.dll`): streams that convolve blocks of
//! float samples with an impulse response (reverb), or run other block
//! transforms, on a coprocessor.
//!
//! A title connects once with a memory block for the DSP, activates
//! streams, and submits one command per block (gains, an input and an
//! output buffer). Activation hands back a status block whose second word is
//! the ticket of the last completed command and whose fourth is its result;
//! the title checks it one block later and treats a late command as an
//! overrun. Commands complete when submitted here.
//!
//! Mono convolutions of 1024-frame blocks are computed on the CPU ([`conv`]):
//! the only streams the title activates (one wet-only convolution on each
//! channel of its two reverb submixes; four 256-frame mixer blocks make one
//! command, gains 1 and 1, input and output apart). The impulse response is
//! the title's wave asset as stored, in the coprocessor's own layout:
//! 2048-float partitions of interleaved complex bins (a last partition
//! starting with the word 0xFFFFACE1 is a marker, not response), convolved
//! with a ring of the input blocks' spectra. The title's code computes no
//! transform, so the layout is read off the assets, not off the code.
// shortcut: stereo and 512-frame convolutions, and the other block
// transforms, are not computed (the title activates none); their outputs
// are zeros. A command is computed where it is submitted, on the title's
// mixer thread.
#![allow(non_snake_case)]
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};

use super::xasync::E_INVALIDARG;
use super::xgameruntime::{HRESULT, S_OK};
use crate::{HleModule, hle_export};

/// The 1024-point real transform the convolution runs on (upstream larp #1824).
mod fft;
/// Frames in one block, as `fft` names it.
const BLOCK_SIZE: usize = conv::BLOCK;

const E_POINTER: HRESULT = 0x8000_4003_u32 as i32;
const E_OUTOFMEMORY: HRESULT = 0x8007_000E_u32 as i32;

const CONVOLUTION: u32 = 1;
/// Option bits that need a stereo stream, and one convolution refuses.
const STEREO_OPTIONS: u32 = 2 | 8;
const NOT_FOR_CONVOLUTION: u32 = 4;

pub struct Dsp {
    max_streams: u32,
    active: Mutex<u32>,
}

/// What activation describes.
#[repr(C, packed)]
pub struct StreamDesc {
    kind: u32,
    options: u32,
    frames: u32,
    channels: u32,
    ir_floats: u32,
    ir: *const f32,
}

/// The status block a stream's owner polls from other threads: atomics, so
/// a poll never races a submission (DropItLikeItsHot fba29a4a9).
#[repr(C)]
pub struct Status {
    submitted: AtomicU32,
    completed: AtomicU32,
    reserved: AtomicU32,
    result: AtomicI32,
}

const _: () = {
    assert!(size_of::<Status>() == 16);
    assert!(align_of::<Status>() == 4);
    assert!(std::mem::offset_of!(Status, submitted) == 0);
    assert!(std::mem::offset_of!(Status, completed) == 4);
    assert!(std::mem::offset_of!(Status, result) == 12);
};

/// What a submission changes, one at a time.
struct Submit {
    /// The last ticket handed out.
    last: u32,
    /// A mono convolution of 1024-frame blocks, computed here ([`conv`]);
    /// `None` for every other stream, whose output is silence.
    conv: Option<conv::Convolver>,
}

pub struct Stream {
    dsp: *mut Dsp,
    frames: u32,
    channels: u32,
    /// Submissions of one stream from several threads take turns: tickets
    /// go up one by one, the convolution's state is never raced, and each
    /// output is whole before `completed` says so.
    submit: Mutex<Submit>,
    status: Box<Status>,
}

/// CPU convolution of mono 1024-frame blocks with a partitioned
/// frequency-domain impulse response.
pub mod conv {
    //! The convolution itself: partitioned overlap-save, the input's 2048-point
    //! transform made as a 1024-point complex transform of the real samples with
    //! a real-to-complex unpack, and back the same way (upstream larp #1824,
    //! ExzoTikStyle, `dsp/fft.rs` as it is there). About 2 to 4 times cheaper a
    //! block than the plain 2048-point complex transforms it replaces, which ran
    //! on the title's time-critical mixer thread. The old engine stays in the
    //! tests as the reference it is checked against.

    use super::fft::{
        CFFT_HALF, FFT_SIZE, HALF_BINS, IFFT_SCALE, Spectrum, bit_reverse_swap, c2r_pack, fft_plan, fft1024,
        pack_zero_padded_input, r2c_unpack,
    };

    /// Frames in one block.
    pub const BLOCK: usize = 1024;
    /// The floats in one impulse response partition (bins 0..1024, interleaved re/im).
    const N: usize = 2 * BLOCK;
    /// The first word of a trailing partition that is not response.
    const MARKER: u32 = 0xFFFF_ACE1;

    const _: () = assert!(N == FFT_SIZE && BLOCK == HALF_BINS);

    pub struct Convolver {
        /// The response's partitions as spectra.
        ir: Vec<Spectrum>,
        /// The last `ir.len()` input spectra, the newest at `pos`.
        ring: Vec<Spectrum>,
        pos: usize,
        work: Box<Spectrum>,
    }

    impl Convolver {
        /// From the title's impulse response; `None` if it holds no whole
        /// partition of response.
        pub fn new(ir: &[f32]) -> Option<Self> {
            let mut partitions = ir.len() / N;
            if partitions > 0 && ir[(partitions - 1) * N].to_bits() == MARKER {
                partitions -= 1;
            }
            if partitions == 0 {
                return None;
            }
            let ir = (0..partitions)
                .map(|p| {
                    let part = &ir[p * N..][..N];
                    let mut s = Spectrum::ZERO;
                    for b in 0..HALF_BINS {
                        s.re[b] = part[2 * b];
                        s.im[b] = part[2 * b + 1];
                    }
                    s
                })
                .collect();
            Some(Self { ir, ring: vec![Spectrum::ZERO; partitions], pos: 0, work: Box::new(Spectrum::ZERO) })
        }

        /// One block: `output` is the convolution's newest 1024 samples,
        /// scaled by the gain ramping from `gains[0]` to `gains[1]`.
        pub fn process(&mut self, input: &[f32; BLOCK], gains: [f32; 2], output: &mut [f32]) {
            let plan = fft_plan();
            let n = self.ir.len();
            let head = self.pos;
            pack_zero_padded_input(input, &mut self.work, plan);
            fft1024::<false, true>(&mut self.work, plan);
            r2c_unpack(&self.work, &mut self.ring[head], plan);

            {
                let (x, h) = (&self.ring[head], &self.ir[0]);
                for b in 0..HALF_BINS {
                    self.work.re[b] = x.re[b] * h.re[b] - x.im[b] * h.im[b];
                    self.work.im[b] = x.re[b] * h.im[b] + x.im[b] * h.re[b];
                }
            }
            for k in 1..n {
                let x = &self.ring[if head >= k { head - k } else { head + n - k }];
                let h = &self.ir[k];
                for b in 0..HALF_BINS {
                    self.work.re[b] += x.re[b] * h.re[b] - x.im[b] * h.im[b];
                    self.work.im[b] += x.re[b] * h.im[b] + x.im[b] * h.re[b];
                }
            }
            self.pos = if head + 1 == n { 0 } else { head + 1 };

            c2r_pack(&mut self.work, plan);
            bit_reverse_swap(&mut self.work, plan);
            fft1024::<true, false>(&mut self.work, plan);

            let [g0, g1] = gains;
            let step = (g1 - g0) / BLOCK as f32;
            for j in 0..CFFT_HALF {
                let (i0, i1) = (2 * j, 2 * j + 1);
                output[i0] = self.work.re[CFFT_HALF + j] * IFFT_SCALE * (g0 + step * i0 as f32);
                output[i1] = self.work.im[CFFT_HALF + j] * IFFT_SCALE * (g0 + step * i1 as f32);
            }
        }
    }

    /// The engine this replaced (2048-point complex transforms), as the
    /// reference for the tests.
    #[cfg(test)]
    pub(super) mod reference {

            use std::sync::OnceLock;
            use super::{BLOCK, N, MARKER};


        type C = (f32, f32);

        struct Fft {
            /// `(cos, sin)` of 2πk/N for k in 0..N/2.
            twiddles: Vec<C>,
            reversed: Vec<u32>,
        }

        fn fft() -> &'static Fft {
            static FFT: OnceLock<Fft> = OnceLock::new();
            FFT.get_or_init(|| {
                let bits = N.trailing_zeros();
                Fft {
                    twiddles: (0..N / 2)
                        .map(|k| {
                            let a = 2.0 * std::f64::consts::PI * k as f64 / N as f64;
                            (a.cos() as f32, a.sin() as f32)
                        })
                        .collect(),
                    reversed: (0..N as u32).map(|i| i.reverse_bits() >> (32 - bits)).collect(),
                }
            })
        }

        impl Fft {
            /// In place, unnormalized: forward with e^(-2πi kn/N), inverse
            /// with e^(+2πi kn/N).
            fn run(&self, buf: &mut [C], inverse: bool) {
                for i in 0..N {
                    let j = self.reversed[i] as usize;
                    if i < j {
                        buf.swap(i, j);
                    }
                }
                let mut len = 2;
                while len <= N {
                    let half = len / 2;
                    let step = N / len;
                    for start in (0..N).step_by(len) {
                        for j in 0..half {
                            let (c, s) = self.twiddles[j * step];
                            let (wr, wi) = if inverse { (c, s) } else { (c, -s) };
                            let (br, bi) = buf[start + j + half];
                            let t = (br * wr - bi * wi, br * wi + bi * wr);
                            let a = buf[start + j];
                            buf[start + j] = (a.0 + t.0, a.1 + t.1);
                            buf[start + j + half] = (a.0 - t.0, a.1 - t.1);
                        }
                    }
                    len *= 2;
                }
            }
        }

        pub struct Convolver {
            /// The response's partitions, `N` floats each.
            ir: Vec<f32>,
            /// The last `partitions` input spectra (bins 0..1024, interleaved),
            /// the newest at `pos`.
            ring: Vec<f32>,
            pos: usize,
            partitions: usize,
            work: Vec<C>,
            acc: Vec<C>,
        }

        impl Convolver {
            /// From the title's impulse response; `None` if it holds no whole
            /// partition of response.
            pub fn new(ir: &[f32]) -> Option<Self> {
                let mut partitions = ir.len() / N;
                if partitions > 0 && ir[(partitions - 1) * N].to_bits() == MARKER {
                    partitions -= 1;
                }
                (partitions > 0).then(|| Self {
                    ir: ir[..partitions * N].to_vec(),
                    ring: vec![0.0; partitions * N],
                    pos: 0,
                    partitions,
                    work: vec![(0.0, 0.0); N],
                    acc: vec![(0.0, 0.0); BLOCK],
                })
            }

            /// One block: `output` is the convolution's newest 1024 samples,
            /// scaled by the gain ramping from `gains[0]` to `gains[1]`.
            pub fn process(&mut self, input: &[f32; BLOCK], gains: [f32; 2], output: &mut [f32]) {
                let fft = fft();
                let work = &mut self.work;
                for (w, &x) in work[..BLOCK].iter_mut().zip(input) {
                    *w = (x, 0.0);
                }
                work[BLOCK..].fill((0.0, 0.0));
                fft.run(work, false);
                let slot = &mut self.ring[self.pos * N..][..N];
                for (b, &(re, im)) in work[..BLOCK].iter().enumerate() {
                    slot[2 * b] = re;
                    slot[2 * b + 1] = im;
                }

                self.acc.fill((0.0, 0.0));
                for k in 0..self.partitions {
                    let t = (self.pos + self.partitions - k) % self.partitions;
                    let x = &self.ring[t * N..][..N];
                    let h = &self.ir[k * N..][..N];
                    for (b, acc) in self.acc.iter_mut().enumerate() {
                        let (xr, xi) = (x[2 * b], x[2 * b + 1]);
                        let (hr, hi) = (h[2 * b], h[2 * b + 1]);
                        acc.0 += xr * hr - xi * hi;
                        acc.1 += xr * hi + xi * hr;
                    }
                }

                work[..BLOCK].copy_from_slice(&self.acc);
                work[BLOCK] = (0.0, 0.0);
                for b in 1..BLOCK {
                    let (re, im) = self.acc[b];
                    work[N - b] = (re, -im);
                }
                fft.run(work, true);

                let scale = 2.0 / N as f32;
                let [g0, g1] = gains;
                for (i, out) in output[..BLOCK].iter_mut().enumerate() {
                    let g = g0 + (g1 - g0) * i as f32 / BLOCK as f32;
                    *out = work[BLOCK + i].0 * scale * g;
                }
                self.pos = (self.pos + 1) % self.partitions;
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn noise(state: &mut u64) -> f32 {
            *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((*state >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
        }

        /// The new engine gives the old one's samples, block after block, for
        /// responses of 1 to 40 partitions (and one ending in the marker).
        #[test]
        fn matches_the_engine_it_replaced() {
            for partitions in [1usize, 2, 3, 7, 40] {
                let mut seed = 0x5eed + partitions as u64;
                let mut ir: Vec<f32> = (0..partitions * N).map(|_| noise(&mut seed) * 0.05).collect();
                if partitions == 7 {
                    ir.extend(std::iter::repeat_n(0.0, N));
                    ir[6 * N + N] = f32::from_bits(MARKER);
                }
                let mut new = Convolver::new(&ir).unwrap();
                let mut old = reference::Convolver::new(&ir).unwrap();
                for block in 0..(partitions + 3) {
                    let input: [f32; BLOCK] = std::array::from_fn(|_| noise(&mut seed));
                    let gains = [0.5 + block as f32 * 0.1, 0.7];
                    let (mut a, mut b) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
                    new.process(&input, gains, &mut a);
                    old.process(&input, gains, &mut b);
                    let peak = b.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-3);
                    let worst = a.iter().zip(&b).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
                    assert!(worst / peak < 1e-4, "partitions {partitions} block {block}: {worst} of {peak}");
                }
            }
        }
    }
}

/// One block of work.
#[repr(C)]
pub struct Command {
    gains: [f32; 2],
    input: *const f32,
    output: *mut f32,
    reserved: u64,
}

pub extern "system" fn XDspConnectWithMaximumStreamLimit(
    base: *mut c_void,
    base_length: u32,
    ir_seconds: u32,
    max_streams: u32,
    max_channels: u32,
    out: *mut *mut Dsp,
) -> HRESULT {
    if base.is_null()
        || !(0x1_0000..=0x1F40_0000).contains(&base_length)
        || ir_seconds > 0x80
        || max_streams > 0x100
        || max_channels > 2
    {
        return E_INVALIDARG;
    }
    if out.is_null() {
        return E_POINTER;
    }
    tracing::debug!(
        base_length,
        ir_seconds,
        max_streams,
        max_channels,
        "audio DSP: connected"
    );
    let dsp = Box::new(Dsp {
        max_streams,
        active: Mutex::new(0),
    });
    // SAFETY: checked non-null.
    unsafe { out.write(Box::into_raw(dsp)) };
    S_OK
}

pub extern "system" fn XDspDisconnect(dsp: *mut Dsp) -> HRESULT {
    if dsp.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: made by `XDspConnectWithMaximumStreamLimit`; disconnected
    // once, after its streams.
    drop(unsafe { Box::from_raw(dsp) });
    S_OK
}

fn valid(desc: &StreamDesc) -> bool {
    let (kind, options, frames, channels) = (desc.kind, desc.options, desc.frames, desc.channels);
    let shape = if kind == CONVOLUTION {
        (1..=2).contains(&channels)
            && matches!(frames, 0x200 | 0x400)
            && options & NOT_FOR_CONVOLUTION == 0
    } else {
        channels == 1 && matches!(frames, 0x200 | 0x400 | 0x800)
    };
    shape && (options & STEREO_OPTIONS == 0 || channels == 2)
}

pub extern "system" fn XDspActivate(
    dsp: *mut Dsp,
    desc: *const StreamDesc,
    status: *mut *const Status,
    stream: *mut *mut Stream,
) -> HRESULT {
    if status.is_null() || stream.is_null() {
        return E_POINTER;
    }
    if dsp.is_null() || desc.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null; the title passes its description.
    let desc = unsafe { &*desc };
    if !valid(desc) {
        return E_INVALIDARG;
    }
    let (kind, options, frames, channels) = (desc.kind, desc.options, desc.frames, desc.channels);
    tracing::trace!(
        kind,
        options,
        frames,
        channels,
        "audio DSP stream: activated"
    );
    {
        // SAFETY: a connection from `XDspConnectWithMaximumStreamLimit`.
        let dsp = unsafe { &*dsp };
        let mut active = dsp.active.lock().unwrap_or_else(|e| e.into_inner());
        if *active >= dsp.max_streams {
            return E_OUTOFMEMORY;
        }
        *active += 1;
    }
    // `LARP_AUDIO_REVERB=0`: the convolutions are wet only, so silence takes the reverb out.
    let conv = if super::audio::reverb() && kind == CONVOLUTION && channels == 1 && frames == conv::BLOCK as u32 {
        let (ir, ir_floats) = (desc.ir, desc.ir_floats);
        // SAFETY: the title's impulse response, `ir_floats` floats, read
        // (copied) here at activation as the hardware takes it.
        let ir = (!ir.is_null() && ir_floats != 0)
            .then(|| unsafe { std::slice::from_raw_parts(ir, ir_floats as usize) });
        ir.and_then(conv::Convolver::new)
    } else {
        None
    };
    let new = Box::new(Stream {
        dsp,
        frames: desc.frames,
        channels: desc.channels,
        submit: Mutex::new(Submit { last: 0, conv }),
        status: Box::new(Status {
            submitted: AtomicU32::new(0),
            completed: AtomicU32::new(0),
            reserved: AtomicU32::new(0),
            result: AtomicI32::new(S_OK),
        }),
    });
    let raw = Box::into_raw(new);
    // SAFETY: checked non-null; `raw` lives until `XDspDeactivate`, and the
    // status pointer is taken after the box gave up ownership.
    unsafe {
        status.write(std::ptr::from_ref(&*(*raw).status));
        stream.write(raw);
    }
    S_OK
}

pub extern "system" fn XDspDeactivate(stream: *mut Stream) -> HRESULT {
    if stream.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: made by `XDspActivate`; deactivated once.
    let stream = unsafe { Box::from_raw(stream) };
    // SAFETY: the connection outlives its streams.
    let dsp = unsafe { &*stream.dsp };
    *dsp.active.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
    S_OK
}

/// Completes the command at once: a mono 1024-frame convolution's output is
/// computed ([`conv`]); any other stream's is silence.
pub extern "system" fn XDspSubmitCommand(
    stream: *mut Stream,
    command: *const Command,
    ticket: *mut u32,
) -> HRESULT {
    if stream.is_null() || command.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: a stream from `XDspActivate`, the title's command; shared, as
    // other threads poll its status.
    let (stream, command) = unsafe { (&*stream, &*command) };
    let mut submit = stream.submit.lock().unwrap_or_else(|e| e.into_inner());
    let next = submit.last.wrapping_add(1);
    submit.last = next;
    stream.status.submitted.store(next, Ordering::Release);
    if !command.output.is_null() {
        if let (Some(c), false) = (submit.conv.as_mut(), command.input.is_null()) {
            // SAFETY: the title's input and output buffers each hold one
            // block of the stream (1024 mono frames) and are apart.
            let (input, output) = unsafe {
                (
                    &*command.input.cast::<[f32; conv::BLOCK]>(),
                    std::slice::from_raw_parts_mut(command.output, conv::BLOCK),
                )
            };
            c.process(input, command.gains, output);
        } else {
            let samples = (stream.frames * stream.channels) as usize;
            // SAFETY: the title's output buffer holds one block of the stream.
            unsafe { std::ptr::write_bytes(command.output, 0, samples) };
        }
    }
    stream.status.result.store(S_OK, Ordering::Relaxed);
    // Release: the output and the result are seen before the ticket is.
    stream.status.completed.store(next, Ordering::Release);
    drop(submit);
    if !ticket.is_null() {
        // SAFETY: optional out parameter.
        unsafe { ticket.write(next) };
    }
    S_OK
}

pub(crate) fn module() -> HleModule {
    HleModule {
        name: "dsp",
        dlls: &["chad.dll"],
        exports: vec![
            hle_export!(XDspConnectWithMaximumStreamLimit),
            hle_export!(XDspDisconnect),
            hle_export!(XDspActivate),
            hle_export!(XDspDeactivate),
            hle_export!(XDspSubmitCommand),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mono 1024-frame convolution is computed while `LARP_AUDIO_REVERB` is on (the
    /// default); off, the stream has no convolver and its output is silence (the branch every
    /// other stream takes).
    #[test]
    fn a_convolution_is_computed_while_the_reverb_is_on() {
        assert!(super::super::audio::reverb(), "default");
        let mut base = vec![0u8; 0x10_0000];
        let mut dsp = std::ptr::null_mut();
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(base.as_mut_ptr().cast(), 0x10_0000, 24, 4, 2, &mut dsp),
            S_OK
        );
        // One partition: the spectrum of an impulse a block late (bin k is (-1)^k), which
        // puts the input out as it came in.
        let ir: Vec<f32> = (0..conv::BLOCK).flat_map(|k| [if k % 2 == 0 { 1.0 } else { -1.0 }, 0.0]).collect();
        let desc = StreamDesc {
            kind: CONVOLUTION,
            options: 0,
            frames: conv::BLOCK as u32,
            channels: 1,
            ir_floats: ir.len() as u32,
            ir: ir.as_ptr(),
        };
        let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
        assert_eq!(XDspActivate(dsp, &desc, &mut status, &mut stream), S_OK);
        let input = [0.5f32; conv::BLOCK];
        let mut output = vec![0f32; conv::BLOCK];
        let command = Command {
            gains: [1.0, 1.0],
            input: input.as_ptr(),
            output: output.as_mut_ptr(),
            reserved: 0,
        };
        assert_eq!(XDspSubmitCommand(stream, &command, std::ptr::null_mut()), S_OK);
        assert!(output.iter().any(|&s| s.abs() > 0.1), "the reverb was not computed");
        assert_eq!(XDspDeactivate(stream), S_OK);
        assert_eq!(XDspDisconnect(dsp), S_OK);
    }

    /// Submissions to one stream from several threads at once each get their own ticket, one
    /// to the total, and the status ends at the last (DropItLikeItsHot fba29a4a9's case).
    #[test]
    fn concurrent_submissions_get_one_ticket_each() {
        const THREADS: usize = 8;
        const EACH: usize = 2_000;
        let mut base = vec![0u8; 0x10_0000];
        let mut dsp = std::ptr::null_mut();
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(base.as_mut_ptr().cast(), 0x10_0000, 24, 4, 2, &mut dsp),
            S_OK
        );
        let desc = StreamDesc {
            kind: 2,
            options: 0,
            frames: 0x200,
            channels: 1,
            ir_floats: 0,
            ir: std::ptr::null(),
        };
        let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
        assert_eq!(XDspActivate(dsp, &desc, &mut status, &mut stream), S_OK);
        let at = stream as usize;
        let mut tickets: Vec<u32> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..THREADS)
                .map(|_| {
                    scope.spawn(move || {
                        let mut output = vec![1.0f32; 0x200];
                        let command = Command {
                            gains: [1.0, 1.0],
                            input: std::ptr::null(),
                            output: output.as_mut_ptr(),
                            reserved: 0,
                        };
                        (0..EACH)
                            .map(|_| {
                                let mut ticket = 0;
                                assert_eq!(XDspSubmitCommand(at as *mut Stream, &command, &mut ticket), S_OK);
                                assert!(output.iter().all(|&s| s == 0.0), "silence before the ticket");
                                ticket
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        tickets.sort_unstable();
        let total = (THREADS * EACH) as u32;
        assert_eq!(tickets, (1..=total).collect::<Vec<_>>());
        // SAFETY: the status lives until the stream is deactivated below.
        let status = unsafe { &*status };
        assert_eq!(status.submitted.load(Ordering::Acquire), total);
        assert_eq!(status.completed.load(Ordering::Acquire), total);
        assert_eq!(status.result.load(Ordering::Acquire), S_OK);
        assert_eq!(XDspDeactivate(stream), S_OK);
        assert_eq!(XDspDisconnect(dsp), S_OK);
    }
}
