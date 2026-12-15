//! (swizz) A reactive mask of our own for DLSS (`LARP_DLSS_AUTO_REACTIVE=1`).
//!
//! The title hands its upscaler neither of FidelityFX's masks (`crate::dlss`,
//! `MASK_SEEN`: every dispatch names none), so DLSS takes its see-through
//! particles (smoke, fire, water spray), which draw no motion of their own,
//! for solid surfaces: their history smears into blobs, and frame generation
//! moves them as the surface behind them. The mask says where the current
//! frame's colour is to be taken over the history.
//!
//! Made as FidelityFX makes it from two pictures (`ffxFsr3UpscalerGenerateReactiveMask`):
//! the picture before the see-through draws and the picture DLSS gets; where
//! they differ, the draws went over. The title's frame, read with
//! `crate::reactive_trace` (2026-12-10, at a waterfall): its particles are the
//! draws into the upscaled picture whose first target blends one plus the
//! target times the second source's colour (`HostPipeline::particles`), in
//! host lists of their own, after the lit scene, its additive lights and its
//! water. So the picture is copied ahead of the first host list of a frame
//! that draws one ([`before_list`], at submission, where the lists' order and
//! the picture's layout are known), and compared at the upscaler's dispatch
//! ([`mask`]). A frame with no such list has the picture copied ahead of the
//! dispatch's own list: an empty mask.
//!
//! `LARP_DLSS_REACTIVE_SHOW=1`: the mask tinted over the upscaled picture
//! (magenta), to see what it takes.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

/// `LARP_DLSS_AUTO_REACTIVE=1`.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_DLSS_AUTO_REACTIVE").is_ok_and(|v| v.trim() == "1");
        tracing::info!(on, show = show(), "DLSS: a reactive mask of our own for the see-through particles (LARP_DLSS_AUTO_REACTIVE)");
        on
    })
}

/// `LARP_DLSS_REACTIVE_SHOW=1`.
fn show() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_DLSS_REACTIVE_SHOW").is_ok_and(|v| v.trim() == "1"))
}

/// The upscaler's colour input (title resource) at its last dispatch.
static COLOUR: AtomicUsize = AtomicUsize::new(0);
/// Host lists with a particle draw into it, not yet submitted.
static MARKED: Mutex<Option<HashSet<u64>>> = Mutex::new(None);
/// Per host list not yet submitted, its draws into the picture: additive
/// ones and others (particles aside). A list of additive draws only is the
/// title's fire (each fire one additive draw, in a list of its own before
/// the particles' lists: swizz's trace, 2026-12-11), its lights drawn in
/// lists with other draws.
static ADDITIVE: Mutex<Option<std::collections::HashMap<u64, (u32, u32)>>> = Mutex::new(None);
/// Host lists that record the upscaler's dispatch, not yet submitted.
static DISPATCHING: Mutex<Option<HashSet<u64>>> = Mutex::new(None);
/// The picture was copied for the frame being submitted.
static COPIED: AtomicBool = AtomicBool::new(false);
/// Counts for the log: frames copied ahead of particles, frames without.
static WITH: AtomicU64 = AtomicU64::new(0);
static WITHOUT: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// The last list this thread marked: one lock a list, not one a draw.
    static LAST: std::cell::Cell<u64> = const { std::cell::Cell::new(u64::MAX) };
}

fn add(set: &Mutex<Option<HashSet<u64>>>, id: u64) {
    set.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).insert(id);
}

fn take(set: &Mutex<Option<HashSet<u64>>>, id: u64) -> bool {
    set.lock().unwrap_or_else(|e| e.into_inner()).as_mut().is_some_and(|s| s.remove(&id))
}

/// The picture before the particles is wanted: for the mask or for the
/// smoke fade ([`fade`]).
fn copying() -> bool {
    on() || fade_wanted()
}

/// A draw recorded on host list `list` into the title's `targets` with its
/// pipeline `pipeline` (title object).
pub(crate) fn drawn(list: u64, targets: &[usize], pipeline: usize) {
    if !copying() {
        return;
    }
    let colour = COLOUR.load(Relaxed);
    if colour == 0 || targets.first() != Some(&colour) {
        return;
    }
    let Some(p) = crate::pipeline::host_pipeline(pipeline as crate::object::This) else { return };
    if p.particles {
        if LAST.with(std::cell::Cell::get) != list {
            LAST.with(|l| l.set(list));
            add(&MARKED, list);
        }
        return;
    }
    let mut lists = ADDITIVE.lock().unwrap_or_else(|e| e.into_inner());
    let e = lists.get_or_insert_with(Default::default).entry(list).or_insert((0, 0));
    if p.additive {
        e.0 += 1;
    } else {
        e.1 += 1;
    }
}

/// The upscaler's dispatch with title resource `colour` as its input, recorded on host list `list`.
pub(crate) fn dispatching(colour: usize, list: u64) {
    crate::framewarp::dispatched();
    let left = if SUBMERGED_NOW.swap(false, Relaxed) {
        SUBMERGED_HOLD
    } else {
        SUBMERGED_LEFT.load(Relaxed).saturating_sub(1)
    };
    SUBMERGED_LEFT.store(left, Relaxed);
    SUBMERGED_FRAME.store(left > 0, Relaxed);
    if copying() {
        COLOUR.store(colour, Relaxed);
        add(&DISPATCHING, list);
    }
    if THIN.load(Relaxed) > 0 {
        COLOUR.store(colour, Relaxed);
    }
    if AUTO.load(Relaxed) || THIN.load(Relaxed) == THIN_AUTO {
        auto_tick();
    }
}

/// Before host list `list` goes to the card (under the submission lock, in
/// order): whether the upscaled picture is to be copied ahead of it (the
/// first list of the frame with particles, or the dispatch's own list in a
/// frame with none), and the picture's host copy to copy.
pub(crate) fn before_list(list: u64) -> Option<Arc<crate::resource::HostTexture>> {
    if !copying() {
        return None;
    }
    let fire = ADDITIVE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
        .and_then(|m| m.remove(&list))
        .is_some_and(|(additive, other)| additive > 0 && other == 0);
    let particles = take(&MARKED, list) || fire;
    let dispatch = take(&DISPATCHING, list);
    let copy = !COPIED.load(Relaxed) && (particles || dispatch);
    if copy {
        COPIED.store(true, Relaxed);
        if particles { &WITH } else { &WITHOUT }.fetch_add(1, Relaxed);
    }
    if dispatch {
        // The next lists are the next frame's.
        COPIED.store(false, Relaxed);
        let (with, without) = (WITH.load(Relaxed), WITHOUT.load(Relaxed));
        if (with + without).is_power_of_two() && with + without >= 64 {
            tracing::info!(with_particles = with, without, "DLSS reactive mask: frames");
        }
    }
    if !copy {
        return None;
    }
    let colour = COLOUR.load(Relaxed) as crate::object::This;
    crate::resource::host_copy(colour)
}

/// Our copy of the picture before the particles, of the picture's
/// description; and the mask at the render size.
struct Textures {
    picture: [u64; 2],
    format: DXGI_FORMAT,
    before: ID3D12Resource,
    mask: ID3D12Resource,
    /// The picture with its particles faded ([`fade`]), what DLSS then gets.
    faded: ID3D12Resource,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Textures {}
// SAFETY: as above.
unsafe impl Sync for Textures {}

static TEXTURES: Mutex<Option<Arc<Textures>>> = Mutex::new(None);
static KEPT: Mutex<Vec<Arc<Textures>>> = Mutex::new(Vec::new());

/// The state our copy rests in between uses: a copy's destination.
const BEFORE_REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COPY_DEST;
/// The mask's: read by a compute shader (DLSS's evaluation, our tint).
const MASK_REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
/// The faded picture's: read by a compute shader (DLSS's evaluation), as the
/// title's colour input is handed to it.
const FADED_REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;

fn texture(
    device: &ID3D12Device,
    size: [u64; 2],
    format: DXGI_FORMAT,
    flags: D3D12_RESOURCE_FLAGS,
    state: D3D12_RESOURCE_STATES,
) -> Option<ID3D12Resource> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: size[0],
        Height: size[1] as u32,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: flags,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation into our own out value.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made) }.ok()?;
    let made = made?;
    crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &made);
    Some(made)
}

/// Our textures for a picture like `picture` (its host copy).
fn textures(picture: &ID3D12Resource) -> Option<Arc<Textures>> {
    // SAFETY: a live texture.
    let desc = unsafe { picture.GetDesc() };
    let size = [desc.Width, u64::from(desc.Height)];
    let mut slot = TEXTURES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = slot.as_ref().filter(|t| t.picture == size && t.format == desc.Format) {
        return Some(t.clone());
    }
    let host = crate::host::host()?;
    let made = Arc::new(Textures {
        picture: size,
        format: desc.Format,
        before: texture(&host.device, size, desc.Format, D3D12_RESOURCE_FLAG_NONE, BEFORE_REST)?,
        mask: texture(&host.device, size, DXGI_FORMAT_R8_UNORM, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, MASK_REST)?,
        faded: texture(&host.device, size, desc.Format, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, FADED_REST)?,
    });
    tracing::info!(width = size[0], height = size[1], format = desc.Format.0, "DLSS reactive mask: textures made");
    // Those replaced may still be read by lists in flight: kept for the run
    // (a new picture size is rare).
    if let Some(old) = slot.replace(made.clone()) {
        KEPT.lock().unwrap_or_else(|e| e.into_inner()).push(old);
    }
    Some(made)
}

/// Records on `list` (one of ours, open) the copy of the picture `host` (its
/// host copy; the layouts the lists submitted so far left it in) into our
/// copy before the particles; true if recorded. (Our textures live for the
/// run: [`textures`] keeps those it replaces.)
pub(crate) fn record_copy(list: &ID3D12GraphicsCommandList, host: &crate::resource::HostTexture) -> bool {
    let Some(t) = textures(&host.texture) else { return false };
    let (there, back) = crate::barriers::bracket(host, crate::barriers::ACCESS_COPY_SOURCE);
    crate::barriers::record_textures(list, &there);
    let location = |resource: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: a borrowed pointer; the location never releases it.
        pResource: unsafe { std::mem::transmute_copy(resource) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    // SAFETY: an open list of ours; our copy rests as a copy's destination;
    // the picture was just taken to a copy's source; the first level of each.
    unsafe { list.CopyTextureRegion(&location(&t.before), 0, 0, 0, &location(&host.texture), None) };
    crate::barriers::record_textures(list, &back);
    true
}

// ---------------------------------------------------------------- the mask pass

const GROUP: u32 = 8;
const HEAPS: usize = 16;
/// Views: the picture before, the picture now, the mask (unordered), the
/// output (unordered, the tint).
const VIEWS: u32 = 4;
const ROOT: &str = "RootConstants(num32BitConstants=4, b0), DescriptorTable(SRV(t0, numDescriptors=2), UAV(u0, numDescriptors=2))";

const SOURCE: &str = r#"
cbuffer Constants : register(b0)
{
    uint width;
    uint height;
    uint out_width;
    uint out_height;
};
Texture2D<float4> before : register(t0);
Texture2D<float4> now : register(t1);
RWTexture2D<float> mask : register(u0);
RWTexture2D<float4> output : register(u1);

// As FidelityFX's generated reactive mask: both pictures tonemapped (a
// reversible Reinhard by the brightest channel), the largest channel's
// change; under a small threshold none, and never quite all (the history
// still damps the noise of what is left).
float3 tonemap(float3 c) { return c / (1.0 + max(max(c.r, c.g), max(c.b, 1e-4))); }

[RootSignature(LARP_REACTIVE_ROOT)]
[numthreads(8, 8, 1)]
void larp_reactive_mask(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= width || id.y >= height)
        return;
    float3 a = tonemap(max(before[id.xy].rgb, 0.0));
    float3 b = tonemap(max(now[id.xy].rgb, 0.0));
    float3 d = abs(b - a);
    float m = max(d.r, max(d.g, d.b)) * 2.0;
    mask[id.xy] = m < 0.04 ? 0.0 : min(m, 0.9);
}

[RootSignature(LARP_REACTIVE_ROOT)]
[numthreads(8, 8, 1)]
void larp_reactive_show(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= out_width || id.y >= out_height)
        return;
    uint2 at = uint2(id.x * width / out_width, id.y * height / out_height);
    float m = mask[at];
    float4 c = output[id.xy];
    output[id.xy] = float4(lerp(c.rgb, float3(4.0, 0.0, 4.0), m * 0.7), c.a);
}
"#;

fn source() -> String {
    format!("#define LARP_REACTIVE_ROOT \"{ROOT}\"\n{SOURCE}")
}

struct Pass {
    root: ID3D12RootSignature,
    mask: ID3D12PipelineState,
    show: ID3D12PipelineState,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

fn pass() -> Option<&'static Pass> {
    static MADE: OnceLock<Option<Pass>> = OnceLock::new();
    MADE.get_or_init(|| {
        let host = crate::host::host()?;
        let compile = |entry| match crate::host::compile(&source(), entry, s!("cs_5_1")) {
            Ok(code) => Some(code),
            Err(e) => {
                tracing::warn!(error = %e, "DLSS reactive mask: the shader did not compile");
                None
            }
        };
        let (mask_code, show_code) = (compile(s!("larp_reactive_mask"))?, compile(s!("larp_reactive_show"))?);
        // SAFETY: the code's own bytes, its root signature inside; plain creations.
        let made = unsafe {
            host.device.CreateRootSignature::<ID3D12RootSignature>(0, &mask_code).and_then(|root| {
                let pso = |code: &[u8]| {
                    let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                        pRootSignature: std::mem::transmute_copy(&root),
                        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                        ..Default::default()
                    };
                    host.device.CreateComputePipelineState::<ID3D12PipelineState>(&desc)
                };
                Ok(Pass { mask: pso(&mask_code)?, show: pso(&show_code)?, root })
            })
        };
        match made {
            Ok(p) => {
                tracing::info!("DLSS reactive mask: the pass is made");
                Some(p)
            }
            Err(e) => {
                tracing::warn!(error = %e, "DLSS reactive mask: the pass was not made");
                None
            }
        }
    })
    .as_ref()
}

struct Heaps(Vec<ID3D12DescriptorHeap>);
// SAFETY: as above.
unsafe impl Send for Heaps {}
static HEAP_LIST: Mutex<Heaps> = Mutex::new(Heaps(Vec::new()));
static NEXT_HEAP: AtomicUsize = AtomicUsize::new(0);

fn heap(device: &ID3D12Device) -> Option<ID3D12DescriptorHeap> {
    let mut heaps = HEAP_LIST.lock().unwrap_or_else(|e| e.into_inner());
    while heaps.0.len() < HEAPS {
        // SAFETY: plain creation.
        let made = unsafe {
            device.CreateDescriptorHeap::<ID3D12DescriptorHeap>(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: VIEWS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })
        };
        heaps.0.push(made.ok()?);
    }
    Some(heaps.0[NEXT_HEAP.fetch_add(1, Relaxed) % HEAPS].clone())
}

/// The format a picture of `format` is read as (a typeless one by its float
/// or unorm kind).
fn read_format(format: DXGI_FORMAT) -> DXGI_FORMAT {
    match format {
        DXGI_FORMAT_R16G16B16A16_TYPELESS => DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R8G8B8A8_TYPELESS => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_R10G10B10A2_TYPELESS => DXGI_FORMAT_R10G10B10A2_UNORM,
        DXGI_FORMAT_R32G32B32A32_TYPELESS => DXGI_FORMAT_R32G32B32A32_FLOAT,
        other => other,
    }
}

/// Records on the title's host list `list`, ahead of the upscaler's
/// evaluation, the mask from our copy and `now` (the picture's host copy,
/// readable by a compute shader there) at `render`: the mask, in a state
/// a compute shader reads, for DLSS. None where it cannot be made (the
/// dispatch goes without, as before). The list holds what it names.
pub(crate) fn mask(list: &crate::host::HostList, now: &ID3D12Resource, render: [u32; 2]) -> Option<ID3D12Resource> {
    if !on() {
        return None;
    }
    let pass = pass()?;
    let t = textures(now)?;
    let host = crate::host::host()?;
    let device = &host.device;
    let heap = heap(device)?;
    let l = &list.list;
    let words = [render[0], render[1], 0, 0];
    // SAFETY: an open list; views of live textures in a heap no frame in
    // flight reads (taken in turn); our textures go from their resting
    // states to the dispatch's and back.
    unsafe {
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let cpu = heap.GetCPUDescriptorHandleForHeapStart();
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu.ptr + i * step };
        for (i, picture) in [&t.before, now].into_iter().enumerate() {
            let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: read_format(t.format),
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
            };
            device.CreateShaderResourceView(Some(picture), Some(&desc), at(i));
        }
        let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: DXGI_FORMAT_R8_UNORM,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } },
        };
        device.CreateUnorderedAccessView(Some(&t.mask), None::<&ID3D12Resource>, Some(&uav), at(2));
        // (The tint's output view, written at [`show_over`]: a null one here.)
        let null = D3D12_UNORDERED_ACCESS_VIEW_DESC { Format: DXGI_FORMAT_R16G16B16A16_FLOAT, ..uav };
        device.CreateUnorderedAccessView(None::<&ID3D12Resource>, None::<&ID3D12Resource>, Some(&null), at(3));
        l.ResourceBarrier(&[
            crate::host::transition(&t.before, BEFORE_REST, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE),
            crate::host::transition(&t.mask, MASK_REST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS),
        ]);
        l.SetDescriptorHeaps(&[Some(heap.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(&pass.mask);
        l.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        l.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
        l.Dispatch(render[0].div_ceil(GROUP), render[1].div_ceil(GROUP), 1);
        l.ResourceBarrier(&[
            crate::host::transition(&t.before, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, BEFORE_REST),
            crate::host::transition(&t.mask, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, MASK_REST),
        ]);
    }
    let mask = t.mask.clone();
    list.hold(Box::new(t));
    Some(mask)
}

/// With `LARP_DLSS_REACTIVE_SHOW=1`, after the evaluation: the mask at
/// `render` tinted over `output` (the upscaled picture's host copy, in the
/// unordered access layout the title hands it in) at `out`.
pub(crate) fn show_over(list: &crate::host::HostList, output: &ID3D12Resource, render: [u32; 2], out: [u32; 2]) {
    if !on() || !show() {
        return;
    }
    let (Some(pass), Some(host)) = (pass(), crate::host::host()) else { return };
    let Some(t) = TEXTURES.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
    let device = &host.device;
    let Some(heap) = heap(device) else { return };
    let l = &list.list;
    let words = [render[0], render[1], out[0], out[1]];
    // SAFETY: as in [`mask`]; the output is in the unordered access layout.
    unsafe {
        // SAFETY: a live texture.
        let format = output.GetDesc().Format;
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let cpu = heap.GetCPUDescriptorHandleForHeapStart();
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu.ptr + i * step };
        let srv = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: read_format(t.format),
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
        };
        device.CreateShaderResourceView(None::<&ID3D12Resource>, Some(&srv), at(0));
        device.CreateShaderResourceView(None::<&ID3D12Resource>, Some(&srv), at(1));
        let uav = |f| D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: f,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } },
        };
        device.CreateUnorderedAccessView(Some(&t.mask), None::<&ID3D12Resource>, Some(&uav(DXGI_FORMAT_R8_UNORM)), at(2));
        device.CreateUnorderedAccessView(Some(output), None::<&ID3D12Resource>, Some(&uav(read_format(format))), at(3));
        l.ResourceBarrier(&[crate::host::transition(&t.mask, MASK_REST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
        // The evaluation's writes to the output before ours (every view's).
        l.ResourceBarrier(&[D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: std::mem::ManuallyDrop::new(None) }),
            },
        }]);
        l.SetDescriptorHeaps(&[Some(heap.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(&pass.show);
        l.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        l.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
        l.Dispatch(out[0].div_ceil(GROUP), out[1].div_ceil(GROUP), 1);
        l.ResourceBarrier(&[crate::host::transition(&t.mask, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, MASK_REST)]);
    }
    list.hold(Box::new(t));
}

// ---------------------------------------------------------------- the smoke fade

/// (swizz) Smoke and fire drawn thinner: the Larp Swizz menu's Smoke Opacity
/// (100, 75, 50 or 25 %, or Auto) and Distance Fade (off, or a distance past
/// which they dissolve). Made from the same two pictures as the mask: the
/// picture before the see-through draws and the picture DLSS gets, the one
/// handed over as the other plus that share of what the draws added
/// ([`fade`]); DLSS then gets ours. Every see-through draw alike: the title
/// simulates its particles on the card, their age is not known here.
///
/// Auto: the time between the title's upscaler dispatches (one a rendered
/// frame) against its own baseline (the quickest of the last minute, drifting
/// up slowly): as frames slow past 5 % over it, smoke goes thinner, down to
/// 40 % at 30 % over; it comes back as they recover, over about a second
/// either way, so nothing pops.
static OPACITY: AtomicU32 = AtomicU32::new(100);
static AUTO: AtomicBool = AtomicBool::new(false);
/// Metres; 0 off.
static DISTANCE: AtomicU32 = AtomicU32::new(0);

/// (swizz) The frame being recorded dispatched the water seen from under it (the camera is
/// under water), and the frame at the last upscaler dispatch did ([`dispatching`]). Under water
/// the water's haze is drawn as see-through draws after the picture copied for the fade, so the
/// fade thinned the haze itself: whole 16 x 16-pixel squares of the far sea floor lost it
/// (New 11, 2026-12-14). No smoke or fire burns there, so the fade stands aside for such a frame.
/// The mark is held for [`SUBMERGED_HOLD`] upscaler dispatches after the last one that saw it:
/// the water's dispatch and the upscaler's are recorded on different threads, so a frame's mark
/// can reach the next frame's dispatch instead, and a mark of one frame flickered on and off.
static SUBMERGED_NOW: AtomicBool = AtomicBool::new(false);
static SUBMERGED_FRAME: AtomicBool = AtomicBool::new(false);
static SUBMERGED_LEFT: AtomicU32 = AtomicU32::new(0);
const SUBMERGED_HOLD: u32 = 60;

/// The water seen from under it was dispatched (`crate::draw`).
pub(crate) fn submerged() {
    SUBMERGED_NOW.store(true, Relaxed);
}

/// From the menu: opacity in percent (100 none), Auto, and the fade distance in metres (0 off).
pub fn set_smoke(opacity: u32, auto: bool, distance: u32, thin: u32) {
    OPACITY.store(opacity.clamp(10, 100), Relaxed);
    AUTO.store(auto, Relaxed);
    DISTANCE.store(distance, Relaxed);
    THIN.store(thin.min(THIN_AUTO), Relaxed);
    tracing::info!(opacity, auto, distance, thin, "smoke fade: set");
}

// ---------------------------------------------------------------- smoke thinning

/// (swizz) Smoke Thinning: part of each see-through particle draw left out,
/// so the card blends fewer layers of smoke (the cost of heavy smoke is
/// overdraw: big puffs blended over each other). 0 off, 1 a quarter, 2 half,
/// [`THIN_AUTO`] by the Auto measure (none until frames slow, up to about
/// half). A draw of several instances draws the first part of them; a draw
/// of one instance whose count is whole quads (6 vertices or indices each,
/// the console's rectangles as expanded included) draws the first part of
/// its quads. Fire (additive) and other draws are never thinned.
static THIN: AtomicU32 = AtomicU32::new(0);
pub(crate) const THIN_AUTO: u32 = 3;
/// For the log: particle draws thinned by instances, by quads, left whole
/// (one quad, or not whole quads), and drawn indirectly (not thinned).
static THINNED: [AtomicU64; 4] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];

fn thin_part() -> f32 {
    match THIN.load(Relaxed) {
        1 => 0.25,
        2 => 0.5,
        THIN_AUTO => ((1.0 - AUTO_STATE.lock().unwrap_or_else(|e| e.into_inner()).now) * 0.8).clamp(0.0, 0.5),
        _ => 0.0,
    }
}

fn thin_count(c: &AtomicU64) {
    let n = c.fetch_add(1, Relaxed) + 1;
    if n.is_power_of_two() && n >= 256 {
        let t: Vec<u64> = THINNED.iter().map(|a| a.load(Relaxed)).collect();
        tracing::info!(by_instances = t[0], by_quads = t[1], whole = t[2], indirect_thinned = t[3], part = thin_part(), "smoke thinning: particle draws");
    }
}

/// A particle draw's `count` (vertices or indices) and `instances` as
/// Smoke Thinning leaves them, for a draw into `targets` with `pipeline`.
pub(crate) fn thinned(targets: &[usize], pipeline: usize, count: u32, instances: u32) -> (u32, u32) {
    // (under water the water's haze is see-through draws too: [`SUBMERGED_NOW`])
    if THIN.load(Relaxed) == 0 || SUBMERGED_FRAME.load(Relaxed) {
        return (count, instances);
    }
    let colour = COLOUR.load(Relaxed);
    if colour == 0 || targets.first() != Some(&colour) {
        return (count, instances);
    }
    if !crate::pipeline::host_pipeline(pipeline as crate::object::This).is_some_and(|p| p.particles) {
        return (count, instances);
    }
    let part = thin_part();
    if part <= 0.0 {
        return (count, instances);
    }
    let keep = 1.0 - part;
    if instances > 1 {
        thin_count(&THINNED[0]);
        return (count, ((instances as f32 * keep).ceil() as u32).max(1));
    }
    if count >= 12 && count % 6 == 0 {
        thin_count(&THINNED[1]);
        let quads = ((count / 6) as f32 * keep).ceil() as u32;
        return (quads.max(1) * 6, instances);
    }
    thin_count(&THINNED[2]);
    (count, instances)
}

/// A particle draw sent indirectly: the 256ths of its records' instances
/// (or quads) the argument clamp is to keep, or None to send it as made.
pub(crate) fn indirect_keep(targets: &[usize], pipeline: usize) -> Option<u32> {
    if THIN.load(Relaxed) == 0 || SUBMERGED_FRAME.load(Relaxed) {
        return None;
    }
    let colour = COLOUR.load(Relaxed);
    if colour == 0 || targets.first() != Some(&colour) {
        return None;
    }
    if !crate::pipeline::host_pipeline(pipeline as crate::object::This).is_some_and(|p| p.particles) {
        return None;
    }
    let part = thin_part();
    if part <= 0.0 {
        return None;
    }
    thin_count(&THINNED[3]);
    Some(((1.0 - part) * 256.0).round().clamp(1.0, 255.0) as u32)
}

fn fade_wanted() -> bool {
    OPACITY.load(Relaxed) < 100 || AUTO.load(Relaxed) || DISTANCE.load(Relaxed) > 0
}

struct Auto {
    last: Option<std::time::Instant>,
    fast: f32,
    base: f32,
    now: f32,
    said: u32,
}
static AUTO_STATE: Mutex<Auto> = Mutex::new(Auto { last: None, fast: 0.0, base: 0.0, now: 1.0, said: 0 });

/// The opacity for this frame.
fn opacity() -> f32 {
    let fixed = OPACITY.load(Relaxed) as f32 / 100.0;
    if !AUTO.load(Relaxed) {
        return fixed;
    }
    AUTO_STATE.lock().unwrap_or_else(|e| e.into_inner()).now.min(fixed.max(0.4))
}

/// The Auto measure, at each upscaler dispatch (one a rendered frame): how
/// much slower frames are than the baseline, as an opacity from 1 down to 0.4.
fn auto_tick() {
    let mut a = AUTO_STATE.lock().unwrap_or_else(|e| e.into_inner());
    let at = std::time::Instant::now();
    let dt = a.last.map_or(0.0, |l| at.duration_since(l).as_secs_f32());
    a.last = Some(at);
    if dt > 0.0 && dt < 0.5 {
        a.fast = if a.fast == 0.0 { dt } else { a.fast + (dt - a.fast) * (dt * 4.0).min(1.0) };
        a.base = if a.base == 0.0 || a.fast < a.base {
            a.base + (a.fast - a.base) * (dt * 0.5).min(1.0)
        } else {
            a.base + (a.fast - a.base) * (dt / 60.0)
        };
    }
    let over = if a.base > 0.0 { a.fast / a.base } else { 1.0 };
    let target = 1.0 - ((over - 1.05) / 0.25).clamp(0.0, 1.0) * 0.6;
    let step = dt.clamp(0.0, 0.1);
    a.now += (target - a.now) * step * 3.0;
    a.now = a.now.clamp(0.4, 1.0);
    if a.now < 0.95 && a.said < 20 {
        a.said += 1;
        tracing::info!(level = a.now, frame_ms = a.fast * 1e3, base_ms = a.base * 1e3, "smoke: auto acting (frames slower than usual)");
    }
}

const FADE_ROOT: &str = "RootConstants(num32BitConstants=8, b0), DescriptorTable(SRV(t0, numDescriptors=3), UAV(u0, numDescriptors=1))";

const FADE_SOURCE: &str = r#"
cbuffer Constants : register(b0)
{
    uint width;
    uint height;
    float opacity;
    float distance;
    float near_plane;
    float far_plane;
    uint inverted;
    uint has_depth;
};
Texture2D<float4> before : register(t0);
Texture2D<float4> now : register(t1);
Texture2D<float> depth : register(t2);
RWTexture2D<float4> faded : register(u0);

[RootSignature(LARP_FADE_ROOT)]
[numthreads(8, 8, 1)]
void larp_smoke_fade(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= width || id.y >= height)
        return;
    float4 a = before[id.xy];
    float4 b = now[id.xy];
    float k = opacity;
    if (distance > 0.0 && has_depth != 0 && far_plane > near_plane)
    {
        float d = depth[id.xy];
        float n = near_plane, f = far_plane;
        float z = inverted != 0 ? n * f / max(n + d * (f - n), 1e-6) : n * f / max(f - d * (f - n), 1e-6);
        // Past the distance, what the draws added dissolves over as far again (a tenth stays).
        k *= lerp(1.0, 0.1, saturate((z - distance) / distance));
    }
    faded[id.xy] = float4(lerp(a.rgb, b.rgb, k), b.a);
}
"#;

struct FadePass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for FadePass {}
// SAFETY: as above.
unsafe impl Sync for FadePass {}

fn fade_pass() -> Option<&'static FadePass> {
    static MADE: OnceLock<Option<FadePass>> = OnceLock::new();
    MADE.get_or_init(|| {
        let host = crate::host::host()?;
        let source = format!("#define LARP_FADE_ROOT \"{FADE_ROOT}\"\n{FADE_SOURCE}");
        let code = match crate::host::compile(&source, s!("larp_smoke_fade"), s!("cs_5_1")) {
            Ok(code) => code,
            Err(e) => {
                tracing::warn!(error = %e, "smoke fade: the shader did not compile");
                return None;
            }
        };
        // SAFETY: the code's own bytes, its root signature inside; plain creations.
        let made = unsafe {
            host.device.CreateRootSignature::<ID3D12RootSignature>(0, &code).and_then(|root| {
                let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                };
                Ok(FadePass { pso: host.device.CreateComputePipelineState::<ID3D12PipelineState>(&desc)?, root })
            })
        };
        match made {
            Ok(p) => {
                tracing::info!("smoke fade: the pass is made");
                Some(p)
            }
            Err(e) => {
                tracing::warn!(error = %e, "smoke fade: the pass was not made");
                None
            }
        }
    })
    .as_ref()
}

/// The format depth `format` is read as by a shader, if it can be.
fn depth_read_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    match format {
        DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_D32_FLOAT | DXGI_FORMAT_R32_FLOAT => Some(DXGI_FORMAT_R32_FLOAT),
        DXGI_FORMAT_R32G8X24_TYPELESS | DXGI_FORMAT_D32_FLOAT_S8X24_UINT => Some(DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS),
        DXGI_FORMAT_R24G8_TYPELESS | DXGI_FORMAT_D24_UNORM_S8_UINT => Some(DXGI_FORMAT_R24_UNORM_X8_TYPELESS),
        DXGI_FORMAT_R16_TYPELESS | DXGI_FORMAT_D16_UNORM => Some(DXGI_FORMAT_R16_UNORM),
        _ => None,
    }
}

/// Records on the title's host list `list`, ahead of the upscaler's
/// evaluation, the picture `now` (its colour input's host copy, readable by
/// a compute shader) with what the see-through draws added faded, at
/// `render`; `depth` the depth input (readable likewise), `planes` its near
/// and far planes. The faded picture, in the state the colour input is
/// handed in, for the upscaler to take instead; None where nothing is faded
/// or it cannot be made (the upscaler takes `now`, as before).
pub(crate) fn fade(
    list: &crate::host::HostList,
    now: &ID3D12Resource,
    depth: Option<&ID3D12Resource>,
    render: [u32; 2],
    planes: [f32; 2],
    inverted: bool,
) -> Option<ID3D12Resource> {
    if !fade_wanted() {
        return None;
    }
    if SUBMERGED_FRAME.load(Relaxed) {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::info!("smoke fade: stands aside under water (the water's haze is see-through draws too)");
        }
        return None;
    }
    let k = opacity();
    let distance = DISTANCE.load(Relaxed) as f32;
    if k >= 0.995 && distance == 0.0 {
        return None;
    }
    let pass = fade_pass()?;
    let t = textures(now)?;
    let host = crate::host::host()?;
    let device = &host.device;
    let heap = heap(device)?;
    let l = &list.list;
    // SAFETY: a live texture.
    let depth_format = depth.and_then(|d| depth_read_format(unsafe { d.GetDesc() }.Format));
    let has_depth = u32::from(depth_format.is_some());
    let words: [u32; 8] = [
        render[0],
        render[1],
        k.to_bits(),
        distance.to_bits(),
        planes[0].min(planes[1]).to_bits(),
        planes[0].max(planes[1]).to_bits(),
        u32::from(inverted),
        has_depth,
    ];
    // SAFETY: as in [`mask`]: an open list, views of live textures in a heap
    // no frame in flight reads, our textures from their resting states to the
    // dispatch's and back.
    unsafe {
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let cpu = heap.GetCPUDescriptorHandleForHeapStart();
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu.ptr + i * step };
        let srv = |format| D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
        };
        device.CreateShaderResourceView(Some(&t.before), Some(&srv(read_format(t.format))), at(0));
        device.CreateShaderResourceView(Some(now), Some(&srv(read_format(t.format))), at(1));
        match (depth, depth_format) {
            (Some(d), Some(f)) => device.CreateShaderResourceView(Some(d), Some(&srv(f)), at(2)),
            _ => device.CreateShaderResourceView(None::<&ID3D12Resource>, Some(&srv(DXGI_FORMAT_R32_FLOAT)), at(2)),
        }
        let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: read_format(t.format),
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } },
        };
        device.CreateUnorderedAccessView(Some(&t.faded), None::<&ID3D12Resource>, Some(&uav), at(3));
        l.ResourceBarrier(&[
            crate::host::transition(&t.before, BEFORE_REST, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE),
            crate::host::transition(&t.faded, FADED_REST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS),
        ]);
        l.SetDescriptorHeaps(&[Some(heap.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(&pass.pso);
        l.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        l.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
        l.Dispatch(render[0].div_ceil(GROUP), render[1].div_ceil(GROUP), 1);
        l.ResourceBarrier(&[
            crate::host::transition(&t.before, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, BEFORE_REST),
            crate::host::transition(&t.faded, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, FADED_REST),
        ]);
    }
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        tracing::info!(opacity = k, distance, has_depth, "smoke fade: the first faded frame");
    }
    let faded = t.faded.clone();
    list.hold(Box::new(t));
    Some(faded)
}
