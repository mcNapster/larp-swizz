//! Skodar: NVIDIA DLSS frame generation through NVIDIA Streamline, as its
//! own frame generator beside the layer's others ([`crate::dlssfg`]), after
//! the way Darner (a fork of the same base, GPL-3.0) drives it. Ported from
//! the larp-framegen build; apart from this tree's own Streamline
//! integration ([`crate::streamline`], its DLSS frame generation), which is
//! not loaded while this one is chosen (only one of them loads Streamline).
//!
//! The difference to the layer's own DLSS frame generation is who shows the
//! frames: here Streamline's swap chain does, at the driver's pace (with the
//! Reflex markers it needs), instead of the layer's pacer. Everything else
//! stays the layer's: the upscaler (DLSS through NGX, or FSR) gives the
//! frame's depth and motion vectors, whose copies [`crate::dlssfg`] already
//! makes, and the host presents as it always does, through Streamline's
//! proxy of its swap chain.
//!
//! Chosen at the start (`frame_generator = skodar` in the settings, or
//! `LARP_FRAME_GENERATOR=skodar`): Streamline has to be in before the
//! host device is made, the host's graphics queue is made through its proxy
//! of the device, and the swap chain through its proxy of the factory. With
//! anything missing (the folder, a signature, the feature on this card, a
//! proxy) the layer runs as it does without it, with a line in the log that
//! says why. The folder is `LARP_SKODAR_PATH`, else `LARP_STREAMLINE_PATH`,
//! else `LARP_STREAMLINE_DIR`, else `streamline` beside the program:
//! `sl.interposer.dll`, `sl.common.dll`, `sl.dlss_g.dll`, `sl.reflex.dll`,
//! `sl.pcl.dll` and `nvngx_dlssg.dll`, NVIDIA's own files. `LARP_DLSS_PATH`
//! is Streamline's second plugin folder, so that NGX, which Streamline sets
//! up with its plugin folders as model folders, still finds DLSS's model.
//!
//! Streamline is used with manual hooking: nothing of D3D12 or DXGI is hooked
//! globally; only the objects handed to `slUpgradeInterface` are proxies.

#![allow(clippy::not_unsafe_ptr_arg_deref)]

pub(crate) mod abi;

use std::ffi::{CStr, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, ID3D12CommandQueue, ID3D12Device, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, IDXGIFactory2};
use windows::core::Interface;

const INTERPOSER: &str = "sl.interposer.dll";
/// NGX's project id: the one [`crate::dlss`] gives NGX, so that both of the
/// process's starts of NGX name the same project.
const PROJECT_ID: &CStr = c"6e0c1f52-5b0a-4c1e-9d63-2f1a7c9b4d10";
const ENGINE_VERSION: &CStr = c"1.0";
/// Frame generation's viewport.
const VIEWPORT: u32 = 0;

/// The state the copies of depth and motion vectors are in at the present
/// (`crate::dlssfg`'s `INPUT_REST`, non-pixel shader resource).
pub(crate) const INPUT_STATE: u32 = 0x40;

/// Skodar is the frame generator chosen at the start (`frame_generator =
/// skodar`).
pub fn wanted() -> bool {
    crate::dlssfg::skodar_asked()
}

/// The folder of Streamline's files.
fn folder() -> PathBuf {
    for name in ["LARP_SKODAR_PATH", "LARP_STREAMLINE_PATH", "LARP_STREAMLINE_DIR"] {
        if let Some(dir) = std::env::var_os(name).filter(|v| !v.is_empty()) {
            return PathBuf::from(dir);
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("streamline")))
        .unwrap_or_else(|| PathBuf::from("streamline"))
}

/// The library's exports.
struct Sl {
    init: abi::SlInit,
    is_feature_supported: abi::SlIsFeatureSupported,
    set_tag_for_frame: abi::SlSetTagForFrame,
    get_feature_requirements: abi::SlGetFeatureRequirements,
    get_feature_version: abi::SlGetFeatureVersion,
    upgrade_interface: abi::SlUpgradeInterface,
    set_constants: abi::SlSetConstants,
    get_native_interface: abi::SlGetNativeInterface,
    get_feature_function: abi::SlGetFeatureFunction,
    get_new_frame_token: abi::SlGetNewFrameToken,
    set_d3d_device: abi::SlSetD3DDevice,
}

static SL: OnceLock<Sl> = OnceLock::new();

/// The per-feature functions, once the device is set.
struct Functions {
    dlssg_set_options: abi::SlDlssgSetOptions,
    dlssg_get_state: abi::SlDlssgGetState,
    reflex_set_options: abi::SlReflexSetOptions,
    reflex_sleep: abi::SlReflexSleep,
    pcl_set_marker: abi::SlPclSetMarker,
    /// Reflex 2 Frame Warp's options, when it was found and is supported ([`reflex2_folder`]).
    latewarp_set_options: Option<abi::SlLatewarpSetOptions>,
    /// `slReflexSetCameraData` (`sl.reflex`): the camera Frame Warp warps from and to.
    reflex_set_camera_data: Option<abi::SlReflexSetCameraData>,
}

/// Reflex 2 Frame Warp (from SFL-Larp v1.1.0/v1.1.1), `LARP_REFLEX2=1`: Streamline's
/// `sl.latewarp` shifts each shown frame to the newest camera just before it is
/// shown, with Skodar frame generation. The folder holding `sl.latewarp.dll`
/// (NVIDIA's, signature checked): `bin\reflex2\`, else Streamline's own.
fn reflex2_folder() -> Option<PathBuf> {
    // On wherever `sl.latewarp.dll` is found; `LARP_REFLEX2=0` turns it off.
    if std::env::var("LARP_REFLEX2").is_ok_and(|v| matches!(v.trim(), "0" | "off")) {
        return None;
    }
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("reflex2")));
    for dir in exe_dir.into_iter().chain(std::iter::once(folder())) {
        let dll = dir.join("sl.latewarp.dll");
        if dll.is_file() {
            return match crate::streamline::verify_signature(&dll) {
                Ok(()) => Some(dir),
                Err(why) => {
                    tracing::warn!("Reflex 2: {} refused ({why}); off", dll.display());
                    None
                }
            };
        }
    }
    tracing::warn!("Reflex 2: LARP_REFLEX2=1, but no sl.latewarp.dll in bin\\reflex2 or Streamline's folder; off");
    None
}
/// Frame Warp was loaded and the card supports it.
static REFLEX2_SUPPORTED: AtomicBool = AtomicBool::new(false);
/// Frame Warp's options were given (turned on).
static REFLEX2_ON: AtomicBool = AtomicBool::new(false);

static FUNCTIONS: OnceLock<Functions> = OnceLock::new();

/// Streamline's proxies, kept for the run: the device the graphics queue
/// was made with, and that queue, which the swap chain is made on.
struct Proxies {
    _device: ID3D12Device,
    queue: ID3D12CommandQueue,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Proxies {}
// SAFETY: as above.
unsafe impl Sync for Proxies {}

static PROXIES: OnceLock<Proxies> = OnceLock::new();

/// Why Streamline's frame generation is not there (empty before the start
/// looked); set once.
static MISSING: OnceLock<String> = OnceLock::new();
/// The host's swap chain is Streamline's proxy.
static SWAP_CHAIN_PROXIED: AtomicBool = AtomicBool::new(false);
/// The most frames the card generates to each of the title's, as the driver
/// last said (1 until it says).
static MOST: AtomicU32 = AtomicU32::new(1);

/// The most to ask for: what the driver says, or up to 5 where larp's RTX 40
/// unlock lifted Streamline's maximum at this start (`crate::mfg_unlock`), or
/// MFG Unlocker is loaded. The driver reports 1 on RTX 40 either way.
fn most_unlocked(said: u32) -> u32 {
    if crate::mfg_unlock::unlocked_now() || crate::mfg_unlocker::loaded() { said.max(5) } else { said }
}

/// What the options last given say: on, and frames generated to each of the
/// title's (0 off). One caller at a time.
struct Given {
    on: bool,
    count: u32,
}

static GIVEN: Mutex<Given> = Mutex::new(Given { on: false, count: 0 });

fn given() -> std::sync::MutexGuard<'static, Given> {
    GIVEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the driver last said after a present: the frames it showed for it
/// (the title's and the generated), and its status.
static SHOWN: AtomicU32 = AtomicU32::new(0);
static STATUS: AtomicU32 = AtomicU32::new(0);
/// Presents with frame generation on, since the start.
static PRESENTS_ON: AtomicU64 = AtomicU64::new(0);

macro_rules! once {
    ($level:ident, $($arg:tt)*) => {{
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| tracing::$level!($($arg)*));
    }};
}

/// Loads Streamline and asks for frame generation and Reflex, where it was
/// chosen; before the host device is made. Fails soft: what is not there is
/// logged and left off.
pub(crate) fn init() {
    if !wanted() {
        let _ = MISSING.set("not chosen at the start (frame_generator = skodar in the settings, then a restart)".into());
        return;
    }
    if let Err(why) = load_and_init() {
        tracing::warn!(folder = %folder().display(), "Skodar (Streamline): {why}; its frame generation is off for this run");
        let _ = MISSING.set(why);
    }
}

fn load_and_init() -> Result<(), String> {
    let dir = folder();
    let path = std::path::absolute(dir.join(INTERPOSER)).map_err(|e| e.to_string())?;
    if !path.is_file() {
        return Err(format!("no {INTERPOSER} in {} (LARP_SKODAR_PATH)", dir.display()));
    }
    crate::streamline::verify_signature(&path)?;
    let sl = match SL.get() {
        Some(sl) => sl,
        None => {
            let loaded = load(&path)?;
            SL.get_or_init(|| loaded)
        }
    };
    let dir_wide = wide(&dir);
    // Its own folder first, then DLSS's (the module's comment).
    let dlss_wide = std::env::var_os("LARP_DLSS_PATH").filter(|p| !p.is_empty()).map(|p| wide(Path::new(&p)));
    let reflex2 = reflex2_folder();
    let reflex2_wide = reflex2.as_deref().filter(|p| *p != dir.as_path()).map(wide);
    let paths: Vec<*const u16> = std::iter::once(dir_wide.as_ptr())
        .chain(dlss_wide.as_ref().map(|w| w.as_ptr()))
        .chain(reflex2_wide.as_ref().map(|w| w.as_ptr()))
        .collect();
    let log_dir = std::env::var_os("LARP_STREAMLINE_LOG").filter(|v| !v.is_empty() && v != "0").map(PathBuf::from);
    let log_wide = log_dir.as_deref().map(wide);
    let mut features = vec![abi::FEATURE_DLSS_G, abi::FEATURE_REFLEX, abi::FEATURE_PCL];
    if reflex2.is_some() {
        features.push(abi::FEATURE_LATEWARP);
    }
    let preferences = abi::Preferences {
        base: abi::BaseStructure::new(abi::PREFERENCES, 1),
        show_console: false,
        log_level: if log_dir.is_some() { abi::LOG_VERBOSE } else { abi::LOG_DEFAULT },
        paths_to_plugins: paths.as_ptr(),
        num_paths_to_plugins: paths.len() as u32,
        path_to_logs_and_data: log_wide.as_ref().map_or(std::ptr::null(), |w| w.as_ptr()),
        allocate_callback: std::ptr::null(),
        release_callback: std::ptr::null(),
        log_message_callback: Some(log_message),
        // No downloads: only what is in the folder runs.
        flags: abi::DISABLE_CL_STATE_TRACKING
            | abi::DISABLE_DEBUG_TEXT
            | abi::USE_MANUAL_HOOKING
            | abi::USE_DXGI_FACTORY_PROXY
            | abi::USE_FRAME_BASED_RESOURCE_TAGGING,
        features_to_load: features.as_ptr(),
        num_features_to_load: features.len() as u32,
        application_id: 0,
        engine: abi::ENGINE_CUSTOM,
        engine_version: ENGINE_VERSION.as_ptr(),
        project_id: PROJECT_ID.as_ptr(),
        render_api: abi::RENDER_API_D3D12,
    };
    // SAFETY: a filled preferences structure; the library copies what it keeps.
    let code = unsafe { (sl.init)(&preferences, abi::SDK_VERSION) };
    if code != abi::RESULT_OK {
        return Err(format!("slInit failed: {} ({code})", abi::result_name(code)));
    }
    let luid = default_adapter_luid().ok_or("no graphics adapter")?;
    let supported = |feature: u32, name: &str| -> Result<(), String> {
        let info = abi::AdapterInfo {
            base: abi::BaseStructure::new(abi::ADAPTER_INFO, 1),
            device_luid: std::ptr::from_ref(&luid).cast(),
            device_luid_size: size_of_val(&luid) as u32,
            vk_physical_device: std::ptr::null_mut(),
        };
        // SAFETY: an adapter description that lives through the call.
        let code = unsafe { (sl.is_feature_supported)(feature, &info) };
        let needs = requirements(sl, feature);
        if code == abi::RESULT_OK {
            tracing::info!(requirements = needs, "Streamline: {name} is supported on this card");
            Ok(())
        } else {
            let hint = match code {
                abi::RESULT_OS_DISABLED_HWS => " (turn on Hardware-accelerated GPU scheduling in Windows' graphics settings)",
                abi::RESULT_DRIVER_OUT_OF_DATE => " (update the NVIDIA driver)",
                _ => "",
            };
            Err(format!("{name} is not supported here: {} ({code}){hint}; {needs}", abi::result_name(code)))
        }
    };
    supported(abi::FEATURE_DLSS_G, "DLSS frame generation")?;
    supported(abi::FEATURE_REFLEX, "Reflex")?;
    if reflex2.is_some() {
        // Not a reason to stop frame generation: Frame Warp only stays off.
        match supported(abi::FEATURE_LATEWARP, "Reflex 2 Frame Warp") {
            Ok(()) => REFLEX2_SUPPORTED.store(true, Relaxed),
            Err(why) => tracing::warn!("Reflex 2: {why}; off for this run"),
        }
    }
    tracing::info!(library = %path.display(), sdk = "2.14.16", "Streamline loaded (manual hooking, no downloads)");
    Ok(())
}

fn requirements(sl: &Sl, feature: u32) -> String {
    // SAFETY: plain data; pointers null, counts zero.
    let mut r: abi::FeatureRequirements = unsafe { std::mem::zeroed() };
    r.base = abi::BaseStructure::new(abi::FEATURE_REQUIREMENTS, 2);
    // SAFETY: a structure to fill.
    if unsafe { (sl.get_feature_requirements)(feature, &mut r) } != abi::RESULT_OK {
        return "requirements not known".into();
    }
    format!(
        "OS {} (needs {}), driver {} (needs {}){}{}",
        r.os_version_detected,
        r.os_version_required,
        r.driver_version_detected,
        r.driver_version_required,
        if r.flags & abi::REQUIRES_HARDWARE_SCHEDULING != 0 { ", hardware GPU scheduling" } else { "" },
        if r.flags & abi::REQUIRES_VSYNC_OFF != 0 { ", v-sync off" } else { "" },
    )
}

/// The adapter the host device is made on (the first: `D3D12CreateDevice`
/// with none named), by its LUID.
fn default_adapter_luid() -> Option<windows::Win32::Foundation::LUID> {
    // SAFETY: plain DXGI queries.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let adapter = factory.EnumAdapters1(0).ok()?;
        Some(adapter.GetDesc1().ok()?.AdapterLuid)
    }
}

fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

fn load(path: &Path) -> Result<Sl, String> {
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    let file = wide(path);
    // Its own folder and System32 only, never the current folder.
    // SAFETY: a terminated full path.
    let module =
        unsafe { LoadLibraryExW(file.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if module.is_null() {
        return Err(format!("{INTERPOSER} did not load ({})", std::io::Error::last_os_error()));
    }
    let find = |name: &CStr| {
        // SAFETY: a loaded module and a terminated name.
        unsafe { GetProcAddress(module, name.as_ptr().cast()) }
            .map(|f| f as *const c_void)
            .ok_or_else(|| format!("{INTERPOSER} has no {}", name.to_string_lossy()))
    };
    macro_rules! get {
        ($name:literal, $t:ty) => {
            // SAFETY: the export of that name has the header's signature.
            unsafe { std::mem::transmute::<*const c_void, $t>(find($name)?) }
        };
    }
    // The module stays loaded for the run.
    Ok(Sl {
        init: get!(c"slInit", abi::SlInit),
        is_feature_supported: get!(c"slIsFeatureSupported", abi::SlIsFeatureSupported),
        set_tag_for_frame: get!(c"slSetTagForFrame", abi::SlSetTagForFrame),
        get_feature_requirements: get!(c"slGetFeatureRequirements", abi::SlGetFeatureRequirements),
        get_feature_version: get!(c"slGetFeatureVersion", abi::SlGetFeatureVersion),
        upgrade_interface: get!(c"slUpgradeInterface", abi::SlUpgradeInterface),
        set_constants: get!(c"slSetConstants", abi::SlSetConstants),
        get_native_interface: get!(c"slGetNativeInterface", abi::SlGetNativeInterface),
        get_feature_function: get!(c"slGetFeatureFunction", abi::SlGetFeatureFunction),
        get_new_frame_token: get!(c"slGetNewFrameToken", abi::SlGetNewFrameToken),
        set_d3d_device: get!(c"slSetD3DDevice", abi::SlSetD3DDevice),
    })
}

/// Streamline's own log lines: errors and warnings in the log (each the
/// first time and then every thousandth), the rest at debug.
unsafe extern "C" fn log_message(kind: u32, message: *const c_char) {
    if message.is_null() {
        return;
    }
    // SAFETY: a terminated message for the call.
    let text = unsafe { CStr::from_ptr(message) }.to_string_lossy();
    let text = text.trim_end();
    if text.contains("was not requested by the host") {
        return;
    }
    match kind {
        abi::LOG_ERROR | abi::LOG_WARN => {
            static SEEN: Mutex<Option<std::collections::HashMap<String, u64>>> = Mutex::new(None);
            // Without its leading `[time][thread]` marks, which change.
            let key = text.rsplit(']').next().unwrap_or(text).trim().to_owned();
            let times = {
                let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
                let seen = seen.get_or_insert_with(Default::default);
                if seen.len() >= 4096 && !seen.contains_key(&key) {
                    1
                } else {
                    let n = seen.entry(key).or_insert(0);
                    *n += 1;
                    *n
                }
            };
            if times == 1 || times.is_multiple_of(1000) {
                if kind == abi::LOG_ERROR {
                    tracing::error!(target: "skodar", times, "{text}");
                } else {
                    tracing::warn!(target: "skodar", times, "{text}");
                }
            }
        }
        _ => tracing::debug!(target: "skodar", "{text}"),
    }
}

/// The host device is made: Streamline is given it, its feature functions
/// are fetched, and the graphics queue is made through its proxy of the
/// device. The native queue behind that proxy, for all the host's graphics
/// work; `None` to make the queue as before.
pub(crate) fn device_made(device: &ID3D12Device) -> Option<ID3D12CommandQueue> {
    let sl = SL.get()?;
    if MISSING.get().is_some() {
        return None;
    }
    let fail = |why: String| {
        tracing::warn!("Streamline: {why}; its frame generation is off for this run");
        let _ = MISSING.set(why);
        None
    };
    // Streamline's maximum is cached by the plug-in start below: lifted
    // first where larp's RTX 40 unlock is on (`crate::mfg_unlock`), as the
    // layer's own Streamline does.
    crate::mfg_unlock::before_streamline_start();
    // SAFETY: the native device.
    let code = unsafe { (sl.set_d3d_device)(device.as_raw()) };
    if code != abi::RESULT_OK {
        return fail(format!("slSetD3DDevice failed: {} ({code})", abi::result_name(code)));
    }
    crate::mfg_unlock::after_streamline_start();
    let function = |feature: u32, name: &CStr| -> Result<*mut c_void, String> {
        let mut f = std::ptr::null_mut();
        // SAFETY: a terminated name and an out pointer.
        let code = unsafe { (sl.get_feature_function)(feature, name.as_ptr(), &mut f) };
        if code != abi::RESULT_OK || f.is_null() {
            return Err(format!("no {} ({}, {code})", name.to_string_lossy(), abi::result_name(code)));
        }
        Ok(f)
    };
    macro_rules! f {
        ($feature:expr, $name:literal, $t:ty) => {
            // SAFETY: the function of that name has the header's signature.
            match function($feature, $name) {
                Ok(f) => unsafe { std::mem::transmute::<*mut c_void, $t>(f) },
                Err(why) => return fail(why),
            }
        };
    }
    let functions = Functions {
        dlssg_set_options: f!(abi::FEATURE_DLSS_G, c"slDLSSGSetOptions", abi::SlDlssgSetOptions),
        dlssg_get_state: f!(abi::FEATURE_DLSS_G, c"slDLSSGGetState", abi::SlDlssgGetState),
        reflex_set_options: f!(abi::FEATURE_REFLEX, c"slReflexSetOptions", abi::SlReflexSetOptions),
        reflex_sleep: f!(abi::FEATURE_REFLEX, c"slReflexSleep", abi::SlReflexSleep),
        pcl_set_marker: f!(abi::FEATURE_PCL, c"slPCLSetMarker", abi::SlPclSetMarker),
        latewarp_set_options: if REFLEX2_SUPPORTED.load(Relaxed) {
            match function(abi::FEATURE_LATEWARP, c"slLatewarpSetOptions") {
                // SAFETY: the plugin's function of that name, with the header's signature.
                Ok(f) => Some(unsafe { std::mem::transmute::<*mut c_void, abi::SlLatewarpSetOptions>(f) }),
                Err(why) => {
                    tracing::warn!("Reflex 2: {why}; off for this run");
                    None
                }
            }
        } else {
            None
        },
        reflex_set_camera_data: if REFLEX2_SUPPORTED.load(Relaxed) {
            match function(abi::FEATURE_REFLEX, c"slReflexSetCameraData") {
                // SAFETY: `slReflexSetCameraData` in `sl.reflex`, matching `sl_reflex.h`.
                Ok(f) => Some(unsafe { std::mem::transmute::<*mut c_void, abi::SlReflexSetCameraData>(f) }),
                Err(why) => {
                    tracing::warn!("Reflex 2: slReflexSetCameraData unavailable ({why})");
                    None
                }
            }
        } else {
            None
        },
    };
    let mut loaded = vec![(abi::FEATURE_DLSS_G, "DLSS frame generation"), (abi::FEATURE_REFLEX, "Reflex")];
    if REFLEX2_SUPPORTED.load(Relaxed) {
        loaded.push((abi::FEATURE_LATEWARP, "Reflex 2 Frame Warp"));
    }
    for (feature, name) in loaded {
        let mut version = abi::FeatureVersion {
            base: abi::BaseStructure::new(abi::FEATURE_VERSION, 1),
            version_sl: abi::Version::default(),
            version_ngx: abi::Version::default(),
        };
        // SAFETY: a structure to fill.
        if unsafe { (sl.get_feature_version)(feature, &mut version) } == abi::RESULT_OK {
            tracing::info!(streamline = %version.version_sl, ngx = %version.version_ngx, "Streamline: {name} loaded");
        }
    }
    // The graphics queue through the device's proxy.
    let mut raw = device.as_raw();
    // SAFETY: an owned reference of ours; on success `raw` is a new proxy
    // that holds its own reference to the device.
    let code = unsafe { (sl.upgrade_interface)(&mut raw) };
    if code != abi::RESULT_OK || raw.is_null() || raw == device.as_raw() {
        return fail(format!("the device was not upgraded: {} ({code})", abi::result_name(code)));
    }
    // SAFETY: the proxy's one reference, now ours.
    let proxy_device = unsafe { ID3D12Device::from_raw(raw) };
    let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
    // SAFETY: plain queue creation through the proxy.
    let proxy_queue: ID3D12CommandQueue = match unsafe { proxy_device.CreateCommandQueue(&desc) } {
        Ok(q) => q,
        Err(e) => return fail(format!("no queue from the device's proxy ({e})")),
    };
    let mut native = std::ptr::null_mut();
    // SAFETY: a proxy queue; the native one comes back with a reference.
    let code = unsafe { (sl.get_native_interface)(proxy_queue.as_raw(), &mut native) };
    if code != abi::RESULT_OK || native.is_null() {
        return fail(format!("no native queue behind the proxy: {} ({code})", abi::result_name(code)));
    }
    // SAFETY: the reference slGetNativeInterface added.
    let native = unsafe { ID3D12CommandQueue::from_raw(native) };
    let _ = FUNCTIONS.set(functions);
    let _ = PROXIES.set(Proxies { _device: proxy_device, queue: proxy_queue });
    tracing::info!("Streamline: the host's graphics queue was made through its proxy of the device");
    Some(native)
}

/// For the swap chain: Streamline's proxy of `factory` and the queue proxy
/// to make it on; `None` to make it as before.
pub(crate) fn swap_chain_factory(factory: &IDXGIFactory2) -> Option<(IDXGIFactory2, ID3D12CommandQueue)> {
    let sl = SL.get()?;
    FUNCTIONS.get()?;
    let queue = PROXIES.get()?.queue.clone();
    let mut raw = factory.as_raw();
    // SAFETY: as for the device: a new proxy with its own reference.
    let code = unsafe { (sl.upgrade_interface)(&mut raw) };
    if code != abi::RESULT_OK || raw.is_null() || raw == factory.as_raw() {
        let why = format!("the DXGI factory was not upgraded: {} ({code})", abi::result_name(code));
        tracing::warn!("Streamline: {why}; its frame generation is off");
        let _ = MISSING.set(why);
        return None;
    }
    // SAFETY: the proxy's reference, now ours.
    Some((unsafe { IDXGIFactory2::from_raw(raw) }, queue))
}

/// Two world-to-view matrices (row vectors) a cut apart: the cameras more
/// than 1.5 m or about 15 degrees from each other. Frame Warp only shifts
/// a frame by the turn and step of one frame's time.
fn camera_cut(a: &abi::Float4x4, b: &abi::Float4x4) -> bool {
    // The camera's place: -t R^T, t the fourth row, R the upper 3x3.
    let place = |x: &abi::Float4x4| -> [f32; 3] {
        std::array::from_fn(|i| -(0..3).map(|j| x[3][j] * x[i][j]).sum::<f32>())
    };
    let (pa, pb) = (place(a), place(b));
    let step = ((pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) + (pa[2] - pb[2]).powi(2)).sqrt();
    // The turn: the axes' dot products (cos of each axis's angle).
    let turn = (0..3).map(|j| (0..3).map(|i| a[i][j] * b[i][j]).sum::<f32>()).fold(1.0f32, f32::min);
    !step.is_finite() || !turn.is_finite() || step > 1.5 || turn < 0.966
}

/// Streamline was loaded and handed the device (its swap chain may wrap ours).
pub(crate) fn loaded() -> bool {
    FUNCTIONS.get().is_some()
}

/// The swap chain was made through the proxy, or could not be (`error`):
/// then it was made as before and Streamline's frame generation stays off.
pub(crate) fn swap_chain_made(proxied: bool, error: Option<&windows::core::Error>) {
    SWAP_CHAIN_PROXIED.store(proxied, Release);
    if proxied {
        tracing::info!("Streamline: the swap chain is Streamline's proxy; its frame generation can run on the host's presents");
    } else {
        let why = format!("the swap chain could not be made through the proxy ({})", error.map(|e| e.to_string()).unwrap_or_default());
        tracing::warn!("Streamline: {why}; made as before, its frame generation off");
        let _ = MISSING.set(why);
    }
}

/// Streamline's frame generation can run: loaded, the device handed over,
/// and the swap chain its proxy.
pub(crate) fn ready() -> bool {
    FUNCTIONS.get().is_some() && SWAP_CHAIN_PROXIED.load(Acquire)
}

/// The most frames Streamline's frame generation makes to each of the
/// title's, or why it is not there. Before the swap chain is made, what the
/// start found.
pub fn offered() -> Result<u32, String> {
    if let Some(why) = MISSING.get() {
        return Err(why.clone());
    }
    if FUNCTIONS.get().is_none() {
        return Err("Streamline did not start".into());
    }
    Ok(most_unlocked(MOST.load(Relaxed).max(1)))
}

// Reflex, for `crate::reflex` while Streamline is in: Streamline's
// frame generation needs its sleep and markers to come through Streamline.

/// Streamline's Reflex can take the layer's sleep and markers.
pub(crate) fn reflex_ready() -> bool {
    FUNCTIONS.get().is_some()
}

/// The driver's low latency mode through Streamline: 0 off, 1 on, 2 on with
/// boost; and its frame limiter's frame time (0: none), which this tree's
/// Reflex frame limiter gives (`crate::reflex`). Streamline's result.
pub(crate) fn reflex_mode(mode: u32, frame_limit_us: u32) -> i32 {
    let Some(f) = FUNCTIONS.get() else { return -1 };
    let options = abi::ReflexOptions {
        base: abi::BaseStructure::new(abi::REFLEX_OPTIONS, 1),
        mode,
        frame_limit_us,
        use_markers_to_optimize: false,
        virtual_key: 0,
        id_thread: 0,
    };
    // SAFETY: filled options.
    unsafe { (f.reflex_set_options)(&options) }
}

fn token(frame: u64) -> Option<*mut abi::FrameToken> {
    let sl = SL.get()?;
    let index = (frame as u32).max(1);
    let mut token = std::ptr::null_mut();
    // SAFETY: an out pointer and an index.
    let code = unsafe { (sl.get_new_frame_token)(&mut token, &index) };
    (code == abi::RESULT_OK && !token.is_null()).then_some(token)
}

/// Reflex's sleep before the simulation of `frame`.
pub(crate) fn reflex_sleep(frame: u64) -> i32 {
    let (Some(f), Some(token)) = (FUNCTIONS.get(), token(frame)) else { return -1 };
    // SAFETY: thread-safe per `sl_reflex.h` for a live frame token.
    unsafe { (f.reflex_sleep)(token) }
}

/// A latency marker (`NV_LATENCY_MARKER_TYPE`, the same numbers as
/// Streamline's `PCLMarker`) for `frame`.
pub(crate) fn reflex_marker(kind: u32, frame: u64) -> i32 {
    let (Some(f), Some(token)) = (FUNCTIONS.get(), token(frame)) else { return -1 };
    // SAFETY: thread-safe per `sl_pcl.h` for a live frame token.
    unsafe { (f.pcl_set_marker)(kind, token) }
}

/// What a frame gives frame generation: our copies of its depth and motion
/// vectors (in [`INPUT_STATE`]) and what its upscaler dispatch said.
pub(crate) struct Frame<'a> {
    pub depth: &'a ID3D12Resource,
    pub vectors: &'a ID3D12Resource,
    pub render: [u32; 2],
    pub vectors_size: [u32; 2],
    /// FidelityFX's: multiplies the motion vectors into render pixels.
    pub vectors_scale: [f32; 2],
    /// In render pixels.
    pub jitter: [f32; 2],
    pub reset: bool,
    pub planes: [f32; 2],
    /// Vertical, radians.
    pub fov: f32,
    pub depth_inverted: bool,
    pub vectors_jittered: bool,
    /// The title's camera, as the layer's own DLSS frame generation gives it
    /// (upstream larp #3838: without it the generated frames tear at a driven
    /// car's bumper and wheels); `None`: the camera made of the field of view
    /// alone, as before (Darner's way), also with `LARP_SKODAR_NO_CAMERA=1`.
    pub camera: Option<CameraConstants>,
}

/// A frame's camera for Streamline: the matrices (rows are vectors), the
/// camera's axes and position in the world, and its projection.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CameraConstants {
    /// World to view (Reflex 2 Frame Warp's camera data).
    pub world_to_view: abi::Float4x4,
    pub view_to_clip: abi::Float4x4,
    pub clip_to_view: abi::Float4x4,
    pub clip_to_prev_clip: abi::Float4x4,
    pub prev_clip_to_clip: abi::Float4x4,
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub forward: [f32; 3],
    pub position: [f32; 3],
    pub near: f32,
    pub far: f32,
    pub fov: f32,
    pub aspect: f32,
    /// No earlier camera to go from (the first frame, or after a cut).
    pub reset: bool,
}

impl CameraConstants {
    /// Every number finite (upstream's `camera_is_finite`): a camera with a
    /// NaN or an infinity in it would spoil every generated frame.
    pub fn finite(&self) -> bool {
        let m = [self.view_to_clip, self.clip_to_view, self.clip_to_prev_clip, self.prev_clip_to_clip];
        m.iter().flatten().flatten().all(|v| v.is_finite())
            && [self.right, self.up, self.forward, self.position].iter().flatten().all(|v| v.is_finite())
            && [self.near, self.far, self.fov, self.aspect].iter().all(|v| v.is_finite())
    }
}

/// `LARP_SKODAR_NO_CAMERA=1`: the camera made of the field of view alone.
pub(crate) fn camera_wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let off = std::env::var("LARP_SKODAR_NO_CAMERA").is_ok_and(|v| v.trim() == "1");
        tracing::info!(
            on = !off,
            "Skodar frame generation: the title's camera given to DLSS-G (upstream #3838; LARP_SKODAR_NO_CAMERA=1 for the field of view alone)"
        );
        !off
    })
}

const IDENTITY: abi::Float4x4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// A left-handed perspective projection in Streamline's layout (row
/// vectors): depth 0 at `near` and 1 at `far`, or reversed (Darner's).
fn projection(near: f32, far: f32, fov_y: f32, aspect: f32, inverted: bool) -> abi::Float4x4 {
    if !(near > 0.0 && fov_y > 0.0 && fov_y < std::f32::consts::PI && aspect > 0.0) {
        return IDENTITY;
    }
    let y = 1.0 / (fov_y * 0.5).tan();
    let x = y / aspect;
    let infinite = !far.is_finite() || far > 1e30 || far <= near;
    let (a, b) = match (infinite, inverted) {
        (false, false) => (far / (far - near), -near * far / (far - near)),
        (false, true) => (near / (near - far), far * near / (far - near)),
        (true, false) => (1.0, -near),
        (true, true) => (0.0, near),
    };
    [[x, 0.0, 0.0, 0.0], [0.0, y, 0.0, 0.0], [0.0, 0.0, a, 1.0], [0.0, 0.0, b, 0.0]]
}

/// The inverse of [`projection`]'s form.
fn unprojection(m: &abi::Float4x4) -> abi::Float4x4 {
    let (x, y, a, b) = (m[0][0], m[1][1], m[2][2], m[3][2]);
    if x == 0.0 || y == 0.0 || b == 0.0 {
        return IDENTITY;
    }
    [[1.0 / x, 0.0, 0.0, 0.0], [0.0, 1.0 / y, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0 / b], [0.0, 0.0, 1.0, -a / b]]
}

/// A frame's constants, as Darner makes them: no camera matrices of the
/// title's are needed, its projection is made of the field of view, the
/// aspect and the depth range; camera motion is in the motion vectors, so
/// the camera stands at the origin and clip-to-previous-clip is the
/// identity.
fn constants(f: &Frame) -> abi::Constants {
    if let Some(c) = f.camera.filter(CameraConstants::finite) {
        return camera_constants(f, &c);
    }
    let (near, far) = (f.planes[0].min(f.planes[1]), f.planes[0].max(f.planes[1]));
    let aspect = f.render[0].max(1) as f32 / f.render[1].max(1) as f32;
    let to_clip = projection(near, far, f.fov, aspect, f.depth_inverted);
    let scale = |i: usize| {
        let s = if f.vectors_scale[i] == 0.0 { f.vectors_size[i] as f32 } else { f.vectors_scale[i] };
        s / f.vectors_size[i].max(1) as f32
    };
    abi::Constants {
        base: abi::BaseStructure::new(abi::CONSTANTS, 2),
        camera_view_to_clip: to_clip,
        clip_to_camera_view: unprojection(&to_clip),
        clip_to_lens_clip: IDENTITY,
        clip_to_prev_clip: IDENTITY,
        prev_clip_to_clip: IDENTITY,
        jitter_offset: f.jitter,
        mvec_scale: [scale(0), scale(1)],
        camera_pinhole_offset: [0.0, 0.0],
        camera_pos: [0.0, 0.0, 0.0],
        camera_up: [0.0, 1.0, 0.0],
        camera_right: [1.0, 0.0, 0.0],
        camera_fwd: [0.0, 0.0, 1.0],
        camera_near: near,
        camera_far: far,
        camera_fov: f.fov,
        camera_aspect_ratio: aspect,
        motion_vectors_invalid_value: 0.0,
        depth_inverted: abi::boolean(f.depth_inverted),
        camera_motion_included: abi::TRUE,
        motion_vectors_3d: abi::FALSE,
        reset: abi::boolean(f.reset),
        orthographic_projection: abi::FALSE,
        motion_vectors_dilated: abi::FALSE,
        motion_vectors_jittered: abi::boolean(f.vectors_jittered),
        min_relative_linear_depth_object_separation: 40.0,
    }
}

/// A frame's constants with the title's camera: as the layer's own DLSS
/// frame generation gives them ([`crate::dlssfg`]).
/// The camera moved more than 5 m since the frame before (a teleport, a
/// new shot the title did not flag): frame generation's history is reset,
/// so no frame is made between two places.
fn jumped(c: &CameraConstants) -> bool {
    static LAST: std::sync::Mutex<Option<[f32; 3]>> = std::sync::Mutex::new(None);
    let now: [f32; 3] = [c.position[0], c.position[1], c.position[2]];
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let before = last.replace(now);
    let Some(b) = before else { return false };
    let d = ((now[0] - b[0]).powi(2) + (now[1] - b[1]).powi(2) + (now[2] - b[2]).powi(2)).sqrt();
    let cut = !d.is_finite() || d > 5.0;
    if cut {
        once!(info, "Streamline frame generation: a camera jump ({d:.0} m) resets its history (said once)");
    }
    cut
}

fn camera_constants(f: &Frame, c: &CameraConstants) -> abi::Constants {
    let scale = |i: usize| {
        let s = if f.vectors_scale[i] == 0.0 { f.vectors_size[i] as f32 } else { f.vectors_scale[i] };
        s / f.vectors_size[i].max(1) as f32
    };
    abi::Constants {
        base: abi::BaseStructure::new(abi::CONSTANTS, 2),
        camera_view_to_clip: c.view_to_clip,
        clip_to_camera_view: c.clip_to_view,
        clip_to_lens_clip: IDENTITY,
        clip_to_prev_clip: c.clip_to_prev_clip,
        prev_clip_to_clip: c.prev_clip_to_clip,
        jitter_offset: f.jitter,
        mvec_scale: [scale(0), scale(1)],
        camera_pinhole_offset: [0.0, 0.0],
        camera_pos: c.position,
        camera_up: c.up,
        camera_right: c.right,
        camera_fwd: c.forward,
        camera_near: c.near,
        camera_far: c.far,
        camera_fov: c.fov,
        camera_aspect_ratio: c.aspect,
        motion_vectors_invalid_value: 0.0,
        depth_inverted: abi::boolean(f.depth_inverted),
        camera_motion_included: abi::TRUE,
        motion_vectors_3d: abi::FALSE,
        reset: abi::boolean(f.reset || c.reset || jumped(c)),
        orthographic_projection: abi::FALSE,
        motion_vectors_dilated: abi::FALSE,
        motion_vectors_jittered: abi::boolean(f.vectors_jittered),
        min_relative_linear_depth_object_separation: 40.0,
    }
}

/// Before the host presents a title frame of `size` through Streamline's
/// swap chain: the frame's constants and tags (with `frame`, the inputs of
/// its upscaler dispatch; without, tags emptied: a menu or a load), and the
/// options for `count` frames generated to it (0 off), given when they
/// change. `number` is the frame's number in Reflex's markers. True if
/// frames are generated to it.
pub(crate) fn present(number: u64, frame: Option<&Frame>, size: [u32; 2], buffers: u32, count: u32) -> bool {
    if !ready() {
        return false;
    }
    let (Some(sl), Some(functions)) = (SL.get(), FUNCTIONS.get()) else { return false };
    let Some(token) = token(number) else {
        once!(warn, number, "Streamline: no frame token; frames are presented as they are");
        return false;
    };
    let viewport = abi::ViewportHandle::new(VIEWPORT);
    if let Some(set) = functions.latewarp_set_options
        && !REFLEX2_ON.swap(true, Relaxed)
    {
        let options = abi::LatewarpOptions { base: abi::BaseStructure::new(abi::LATEWARP_OPTIONS, 1), reserved: 0, active: true };
        // SAFETY: filled options for the viewport, on the presenting thread.
        let code = unsafe { set(&viewport, &options) };
        tracing::info!(code, result = abi::result_name(code), "Reflex 2 Frame Warp: turned on");
    }
    let mut given = given();
    let tagged = match frame {
        Some(f) if count > 0 => {
            let constants = constants(f);
            // SAFETY: constants for this frame and viewport.
            let code = unsafe { (sl.set_constants)(&constants, token, &viewport) };
            if code != abi::RESULT_OK {
                once!(warn, "Streamline frame generation: slSetConstants: {} ({code})", abi::result_name(code));
            }
            // Reflex 2 Frame Warp: the camera that drew this frame, and the
            // newest one read now, so it warps the difference between them
            // alone (SFL-Larp v1.1.1: passing the frame before's camera
            // warped a whole frame too far, doubled edges).
            if REFLEX2_ON.load(Relaxed)
                && let Some(set_cam) = functions.reflex_set_camera_data
                && let Some(c) = f.camera.as_ref()
            {
                // A cut (a teleport, a cutscene's new shot, the title's
                // reset): nothing to warp from; the frame as drawn. Else the
                // old frame is stretched toward a camera far away (a smear).
                let latest = crate::dlssfg::camera_world_to_view_now()
                    .filter(|now| !(f.reset || c.reset) && !camera_cut(&c.world_to_view, now))
                    .unwrap_or(c.world_to_view);
                let data = abi::ReflexCameraData {
                    base: abi::BaseStructure::new(abi::REFLEX_CAMERA_DATA, 1),
                    world_to_view: latest,
                    view_to_clip: c.view_to_clip,
                    prev_rendered_world_to_view: c.world_to_view,
                    prev_rendered_view_to_clip: c.view_to_clip,
                };
                // SAFETY: filled camera data for this frame's token and the viewport.
                let code = unsafe { set_cam(&viewport, token, &data) };
                if code != abi::RESULT_OK {
                    once!(warn, "Reflex 2 Frame Warp: slReflexSetCameraData: {} ({code})", abi::result_name(code));
                } else {
                    once!(info, "Reflex 2 Frame Warp: camera data given");
                }
            }
            let mut depth = abi::Resource::texture(f.depth.as_raw(), INPUT_STATE);
            let mut vectors = abi::Resource::texture(f.vectors.as_raw(), INPUT_STATE);
            let tags = [
                abi::ResourceTag::new(&mut depth, abi::BUFFER_DEPTH, abi::VALID_UNTIL_PRESENT, abi::Extent::sized(f.render)),
                abi::ResourceTag::new(&mut vectors, abi::BUFFER_MOTION_VECTORS, abi::VALID_UNTIL_PRESENT, abi::Extent::sized(f.vectors_size)),
            ];
            // SAFETY: tags of live textures in the state they are in at the
            // present, which follows the lists that wrote them on the queue.
            let tagged = unsafe { (sl.set_tag_for_frame)(token, &viewport, tags.as_ptr(), tags.len() as u32, std::ptr::null_mut()) };
            if tagged != abi::RESULT_OK {
                once!(warn, "Streamline frame generation: slSetTagForFrame: {} ({tagged})", abi::result_name(tagged));
            }
            once!(
                info,
                render = ?f.render,
                motion_vectors = ?f.vectors_size,
                picture = ?size,
                near = constants.camera_near,
                far = constants.camera_far,
                fov = constants.camera_fov,
                depth_inverted = f.depth_inverted,
                jitter = ?constants.jitter_offset,
                mvec_scale = ?constants.mvec_scale,
                "Streamline frame generation: the first frame with depth and motion vectors tagged"
            );
            code == abi::RESULT_OK && tagged == abi::RESULT_OK
        }
        _ => {
            if given.on {
                // What was tagged may no longer hold what it did.
                let tags = [abi::BUFFER_DEPTH, abi::BUFFER_MOTION_VECTORS]
                    .map(|kind| abi::ResourceTag::new(std::ptr::null_mut(), kind, abi::VALID_UNTIL_PRESENT, abi::Extent::sized(size)));
                // SAFETY: null tags.
                unsafe { (sl.set_tag_for_frame)(token, &viewport, tags.as_ptr(), tags.len() as u32, std::ptr::null_mut()) };
            }
            false
        }
    };
    let on = tagged && count > 0;
    let wanted = if on { count } else { 0 };
    if on != given.on || wanted != given.count {
        let mut options = abi::DlssgOptions::new(if on { abi::DLSSG_ON } else { abi::DLSSG_OFF });
        options.flags = abi::DLSSG_RETAIN_RESOURCES_WHEN_OFF;
        options.num_back_buffers = buffers;
        options.color_width = size[0];
        options.color_height = size[1];
        options.on_error_callback = Some(present_error);
        options.num_frames_to_generate = 1;
        if on {
            // The most the driver makes for these back buffers and size.
            let mut state = abi::DlssgState::default();
            // SAFETY: a structure to fill, with the options it reads.
            let code = unsafe { (functions.dlssg_get_state)(&viewport, &mut state, &options) };
            let said = if code == abi::RESULT_OK { state.num_frames_to_generate_max.max(1) } else { 1 };
            MOST.store(said, Relaxed);
            // Past the driver's 1 on RTX 40 only once the model is patched
            // too (`crate::mfg_unlock::allowed`, 1 until then).
            let most = most_unlocked(said);
            options.num_frames_to_generate = if most > said { crate::mfg_unlock::allowed(count.min(most)) } else { count.min(most) };
        }
        // SAFETY: filled options for the viewport, on the presenting thread.
        let code = unsafe { (functions.dlssg_set_options)(&viewport, &options) };
        tracing::info!(
            on,
            generated_each = if on { options.num_frames_to_generate } else { 0 },
            code,
            result = abi::result_name(code),
            "Streamline frame generation switched"
        );
        if code == abi::RESULT_OK || code == abi::RESULT_WARN_OUT_OF_VRAM {
            given.on = on;
            given.count = wanted;
            if !on {
                SHOWN.store(0, Relaxed);
            }
        }
    }
    if given.on {
        let presents = PRESENTS_ON.fetch_add(1, Relaxed) + 1;
        if (presents == 1 || presents == 240)
            && let Some(host) = crate::host::host()
        {
            host.log_video_memory(if presents == 1 {
                "right before the first present with Streamline's frame generation on"
            } else {
                "240 presents with Streamline's frame generation on later"
            });
        }
    }
    given.on
}

unsafe extern "C" fn present_error(error: *const i32) {
    // SAFETY: the error for the call.
    let code = unsafe { error.as_ref() }.copied().unwrap_or(0);
    once!(warn, hresult = format_args!("{:#x}", code as u32), "Streamline frame generation: a present failed");
}

/// After the host's present through Streamline's swap chain: what the
/// driver showed for it, and a change of its status, for the log.
pub(crate) fn presented() {
    if !ready() || !given().on {
        return;
    }
    let Some(functions) = FUNCTIONS.get() else { return };
    let mut state = abi::DlssgState::default();
    let viewport = abi::ViewportHandle::new(VIEWPORT);
    // SAFETY: a structure to fill, no options.
    let code = unsafe { (functions.dlssg_get_state)(&viewport, &mut state, std::ptr::null()) };
    if code != abi::RESULT_OK {
        return;
    }
    SHOWN.store(state.num_frames_actually_presented, Relaxed);
    // The panel's shown rate (F9) counts the frames Streamline added to the present.
    crate::overlay::perf::presented_more(u64::from(state.num_frames_actually_presented.saturating_sub(1)));
    if state.num_frames_to_generate_max > 0 {
        MOST.store(state.num_frames_to_generate_max, Relaxed);
    }
    let before = STATUS.swap(state.status, Relaxed);
    if state.status != before {
        tracing::warn!(
            status = format_args!("{:#x}", state.status),
            "Streamline frame generation: status changed (0 fine, 1 picture too small, 2 Reflex not seen, 4 HDR format, \
             8 constants not valid, 16 back buffer index not asked)"
        );
    }
}

/// The host's swap chain buffers are about to be made again: frame
/// generation is off until the next present that tags a frame (Streamline
/// asks so).
pub(crate) fn resizing() {
    if !ready() {
        return;
    }
    let Some(functions) = FUNCTIONS.get() else { return };
    let mut given = given();
    if given.on {
        let options = abi::DlssgOptions::new(abi::DLSSG_OFF);
        let viewport = abi::ViewportHandle::new(VIEWPORT);
        // SAFETY: filled options.
        unsafe { (functions.dlssg_set_options)(&viewport, &options) };
        given.on = false;
        given.count = 0;
        SHOWN.store(0, Relaxed);
    }
}

/// Frames the driver showed for the title's last presented one (its own and
/// the generated), 0 while Streamline's frame generation is off.
pub fn shown_each() -> u32 {
    SHOWN.load(Relaxed)
}

/// Frames generated to each of the title's as last given (0 off).
pub(crate) fn generating() -> u32 {
    let given = given();
    if given.on { given.count.min(most_unlocked(MOST.load(Relaxed))) } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> CameraConstants {
        let m = [[1.5, 0.0, 0.0, 0.0], [0.0, 2.0, 0.0, 0.0], [0.0, 0.0, 0.001, -1.0], [0.0, 0.0, 0.15, 0.0]];
        CameraConstants {
            view_to_clip: m,
            world_to_view: IDENTITY,
            clip_to_view: IDENTITY,
            clip_to_prev_clip: IDENTITY,
            prev_clip_to_clip: IDENTITY,
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            forward: [0.0, 0.0, -1.0],
            position: [10.0, 20.0, 30.0],
            near: 0.15,
            far: 10000.0,
            fov: 1.0,
            aspect: 2.0,
            reset: false,
        }
    }

    #[test]
    fn the_titles_camera_is_given_when_finite_and_not_otherwise() {
        let c = camera();
        assert!(c.finite());
        let mut bad = c;
        bad.clip_to_prev_clip[1][2] = f32::NAN;
        assert!(!bad.finite());
        let mut far = c;
        far.far = f32::INFINITY;
        assert!(!far.finite());
    }
}
