# Credits

This branch (`larp-base`) is **larp** by CNF, imported on 2026-12-05 from the
source archive the owner provided (`src.zip`); updated the same day from a newer archive (SHA-256 `936c4c11afc04b820ba17ac63f12114678adad36cccf2d78339cf5ce776a193b`).
larp is GPL-3.0-or-later (`LICENSE`) and is based on VIctory by Marvisak and its contributors (GPL-3.0).
Changes made at import: the `xtask` policy check and hook, `LARP_SHADERS_DIR` in `apps/larp/build.rs`, this file. Later changes are the commits on top.

Not in the repository: `shaders/replace/*.hlsl|.views|.interface|.hlsli` are larp's translations
of the title's own shader programs, which `docs/asset-policy.md` keeps out. The build reads
them from `LARP_SHADERS_DIR` (on the owner's PC: `C:/path/to/larp-shaders`).

Third-party code shipped by larp:
- D3D12 Memory Allocator (AMD, MIT): `crates/larp-gpu/d3d12ma/` (`LICENSE.txt`, `NOTICES.txt`).
- NVIDIA Image Scaling (NVIDIA, MIT): `crates/larp-gpu/src/nis/NIS_Scaler.h`.
- AMD FidelityFX CAS 1.20190610 (AMD, MIT): `crates/larp-gpu/src/cas/ffx_a.h`, `ffx_cas.h` (`cas/LICENSE.txt`),
  from GPUOpen-Effects/FidelityFX-CAS, unchanged but for `ffx_a.h`'s CPU-only half float tables, cut out (marked there).
- `xtask/` (asset-policy check, git hook) is ours, from DropItLikeItsHot.
- `package/configure.cmd`, `series-x.cmd`, `series-s.cmd`, `bin/configure.ps1`, `bin/launch.ps1` are CNF's, verbatim
  from larp's release package (the tester package, `scripts/package-testers.ps1`, ships them as larp's does).
- `swizz-launcher/` (the Larp Swizz launcher, `larpswizz.exe`) and `scripts/build-launcher.ps1` are ours. The earlier
  launcher (from DropItLikeItsHot's DILIH launcher), its updater and the Titan One font it embedded are no longer in
  the tree.
- Ray-tracing position fetch (`LARP_RT_POSITION_FETCH`: `crates/larp-gpu/src/posfetch.rs`,
  `xtask posfetch610`) is ported from DropItLikeItsHot's prototype (branch `feat/rt-position-fetch`,
  commit 42d3b0ad9, `dilih-gpu` `hwrt/posfetch.rs`). The preview runtime and compiler it uses (Agility SDK
  1.722.0-preview, DXC 1.10.2605.37-preview, Microsoft) are fetched locally, not committed.
- DLSS Ray Reconstruction (`LARP_UPSCALER=dlss-rr`: `crates/larp-gpu/src/gbuffer.rs`, `rrdecode.rs`, the RR path of
  `dlss.rs`) is ours, ported from DropItLikeItsHot (`dilih-gpu` `streamline/rr.rs`, `streamline/rr_decode.rs`; the
  denoiser hashes in `README.md` from its `rrdenoise.rs`), moved from Streamline to direct NGX. NGX feature and
  parameter names are from NVIDIA's public DLSS SDK headers (`nvsdk_ngx_defs_dlssd.h`,
  `nvsdk_ngx_helpers_dlssd_d3d.h`); nothing of NVIDIA's is in the repository.
- `LARP_RT_FAST_TRACE` (`crates/larp-gpu/src/rt.rs`, `fast_trace_flags`) is ours, after DropItLikeItsHot's
  `DILIH_HW_RT_FAST_TRACE` (`dilih-gpu` `hwrt.rs`, branch `integrate/all-on`).
- `LARP_NO_VIGNETTE` (`crates/larp-shader/src/emit/by_hash/no_vignette.rs`, its switch in `by_hash.rs` and the
  launcher's Vignette row) is ours, made for larp-dilih.
- `LARP_SHARPEN_MODE=cas` (the CAS path of `crates/larp-gpu/src/sharpen.rs`), `LARP_LUMASHARPEN` and `LARP_VIBRANCE`
  (`crates/larp-gpu/src/postfx.rs`) and their launcher rows are ours, made for larp-dilih; luma sharpening and
  vibrance are written from the published algorithms, with no ReShade or SweetFX source.

- `LARP_FILLED_LEVELS` (`crates/larp-gpu/src/texevents.rs`: `filled_on` and what follows it, `find`) and
  `LARP_CULL_FIRST` (`crates/larp-gpu/src/cullfirst.rs`, its program-name reader and chain names as they were)
  are ours, ported from DropItLikeItsHot (commit 827990626 `DILIH_FILLED_LEVELS`/`DILIH_FILLED_WATCH`, `dilih-gpu`
  `filled.rs`; commit d9bfc1cf9 `DILIH_CULL_FIRST`, `dilih-gpu` `cullwatch.rs` and `pipeline/make.rs`
  `program_name`), fitted to larp's texture registry and pipeline waits.

- Refused pipelines (`crates/larp-gpu/src/hostcaps.rs`; `retry_conservative` and `LARP_REFUSE_PIPELINES` in
  `pipeline/host.rs`; `indirect::guard`/`bound`; the device-removed data mark in `host.rs`; `translate_conservative`
  and `set_host_min_wave` in `larp-shader`) are ours, from DropItLikeItsHot (branch `fix/larp-refused-pipelines`),
  after a player's report on a larp fork; shared with other larp forks as a patch under GPL-3.0-or-later.

Ported into larp's translator (`crates/larp-shader/src/emit/levers.rs`, each off unless its switch is `1`):
- From DropItLikeItsHot (RicerBoy/DropItLikeItsHot, GPL-3.0-or-later), `crates/dilih-shader/src/emit/`:
  - `LARP_MINMAX_NONZERO` (its `minmax_nz.rs`, after Darner de329bf `DARNER_MINMAX_NONZERO`, GPL-3.0);
  - `LARP_BFE_NATIVE` (its `bfe_native.rs`, after Tidewalk's `bfe_native`, GPL-3.0);
  - `LARP_COLOUR_GUARD` (its `colour_guard.rs`: `DILIH_NAN_GUARD` with `DILIH_HDR_CLAMP`, the bound after Darner);
  - `LARP_BARRIER_UAV` (its `barrier_uav.rs`, after Tidewalk's `barrier_uav` by jarvixaiassistant-glitch, GPL-3.0-or-later);
  - `Module::float_k` in `emit/bitcode/opt.rs` (its `bitcode/opt.rs`).
- Keeping the XMA rings full (`LARP_AUDIO_PRIORITY`, `LARP_AUDIO_BUFFER_MS`, `LARP_XMA_HOLD_MS`, `LARP_XMA_REFILL`:
  `crates/larp-hle/src/modules/audio.rs`) is ours, ported from DropItLikeItsHot's crackle fix (commit a5bf04829,
  defaults from caa712a1b; `dilih-hle` `modules/audio.rs`), fitted to larp's two locks per context.
- DirectStorage (`crates/larp-hle/src/modules/dstorage/`) is ours where ported from DropItLikeItsHot: the
  decoded-result store written round under its cap with the index written aside and renamed over, and no growing
  under 20 GB free (ba9803b76, `DILIH_DSTORAGE_DISK_CACHE_GB`; into larp's `store.rs`, `LARP_DSTORAGE_CACHE_GB`),
  hits read straight into the destination (`LARP_DSTORAGE_HIT_DIRECT`) and the workers' stage timing
  (`LARP_DSTORAGE_STAGES`, in `stats.rs`) (0d6870a78), and `same.rs` (`LARP_DSTORAGE_SAME`, 36749795e), which
  DropItLikeItsHot took from readmet3xt-lab/foxhound's DSTORAGE_SAME switch (its 0433dc9, ad49c2d, d406463;
  GPL-3.0).
- From Darner (tyr0nsur/Darner, GPL-3.0), commits by cafe:
  - `LARP_LEGACY_NEUTRAL` (6f070e3, `rdna::NEUTRAL` with `DARNER_RDNA_FLOAT`'s legacy products);
  - `LARP_LEGACY_FINITE` and `Module::assumed_finite` (de329bf, `DARNER_LEGACY_FINITE`);
  - `LARP_MOVREL_WATERFALL` in `src/resource.rs` (de329bf, `DARNER_MOVREL_WATERFALL`);
  - `LARP_TILE_BALANCE_CAP`, off unless `1` (de329bf, `DARNER_SHADER_LOOP_LIMIT_OF`'s default for
    `CS_ShadowTileBalanceRTCost`; cafe measured 0.88 ms less a frame on an RTX 2080 Ti, but here it left
    16 x 16 shadow tiles as staircases, so it is off by default).
  - The effect toggles `LARP_NO_DOF`, `LARP_NO_SCREEN_OVERLAY` and `LARP_NO_SCREEN_GRADIENT`
    (`crates/larp-shader/src/emit/strips.rs`, from `darner-shader`'s `emit/postfx.rs`; the overlay after the
    VIctory builds, the gradient after ZiZc3's VI-Patch "No Dark Edges"), and `LARP_NO_AIM_VIGNETTE` and
    `LARP_NO_LENS_FLARE` (`apps/larp/src/effects.rs`, from `darner-loader`'s `vi_patch.rs`, after ZiZc3's
    VI-Patch, github.com/ZiZc3/VI-Patch).
- Weather fix Classic (`apps/larp/src/weather.rs`, `LARP_WEATHER=classic`): ZiZc3's VI-Patch "Weather fix
  Classic" for the PS5 game (github.com/ZiZc3/VI-Patch), found again in the Xbox title and written for it,
  with the weather type count read from the game rather than fixed. VI-Patch's chapter-following Weather fix
  is by ZiZc3, TaPiOn- and idarius.
- Placed views' unused words cleared before they are looked up (`crates/larp-gpu/src/descriptor.rs`
  `normal_placed`, `LARP_PLACED_NORMAL=0` turns it off): from Darner (`darner-gpu` `descriptor.rs` `normal_placed`,
  GPL-3.0), without its `DARNER_PLACED_FOLD`.
- The range allocator fix (`apps/larp/src/hooks.rs` `range_allocator`, `larp_game::hooks::RangeAllocator`: the
  slot ensure under the allocator's own lock, the free-node check rejecting the -1 link; issue #395's freezes and
  wild write) is VIctory PR #466's, by vMohammad24 (GPL-3.0-or-later).
- From Gimzzy-Larp 2.0.0 (GPL-3.0-or-later): `v_interp_p2_f16` obeying omod, clamp and the high-half write
  (`crates/larp-shader/src/emit/lower.rs` `finish_f16`), and the driving camera's auto-centre switch
  (`crates/larp-hle/src/vehicle.rs`, `LARP_VEHICLE_AUTO_CENTER`), which Gimzzy ported from gamingwithhomie/larp
  (459db13), itself from Darner (`darner-hle/src/mousehook.rs`, TrustNo1). The same seat reading switches the
  mouse and keyboard's driving keys on in a driver's seat (`DriveAuto`, `gameinput/mnk.rs`), as gamingwithhomie's
  larp 1.1.8 "keyboard driving" and Darner do.
- Vendor support (`docs/vendor-support.md`; `crates/larp-gpu/src/vendor.rs` is ours). From gamingwithhomie/larp's
  `amd-test` branch (GPL-3.0): `LARP_LOOP_EXIT` and `LARP_JOIN_EDGES` (ca64b8f7f by ambrosia-works, after
  cool_fox 6becc5fc2 and 1e316adbe); by gamingwithhomie: `LARP_BVH_FENCES` and `LARP_FSR_VERSION` (63a8adf4b, the fences after
  Belobug's AMD fork 72e748ea and Darner's `builder_fences`), `LARP_FSR_AUTO_EXPOSURE` and `LARP_FSR_PRE_EXPOSURE`
  (e576f3f25, after lobomfz's xmem fork PR #442), the 1,000,000-view heap with `LARP_VIEW_HEAP=uncapped` (88f695029,
  after iceboerg00/larp-amd 45cc4f60); here the shader switches are on by default for AMD cards only. `LARP_MAD64_CARRY_DWORDS` is
  ported from DropItLikeItsHot (79c0c93f9, `DILIH_MAD64_CARRY_DWORDS`).

From gamingwithhomie/larp (the larp community repository, github.com/gamingwithhomie/larp, GPL-3.0; branch
`port/larp-homie`): its fixes are cherry-picked with `-x`, keeping each author (translator, crash, saves, storage,
pipeline cache, readback and GPU CPU-overhead fixes; DualSense/DualShock 4 HID, adaptive triggers and PlayStation
prompts, b8c34eb5a). Hand-ported parts, credited in their commits:
- the AMD breakable-glass prepass skip and `LARP_LEAVE_OUT`, HDR10 output (`LARP_HDR`, `crates/larp-gpu/src/hdr.rs`,
  ported there from Darner) and live exposure (`LARP_EXPOSURE`): gamingwithhomie, dfb445b01;
- the DirectStorage and preload tuning switches (`LARP_DSTORAGE_STAGING_MB`, `LARP_DSTORAGE_WORKERS`,
  `LARP_PRELOAD_THREADS`): gamingwithhomie, 6ad6d8778.
- full keyboard and mouse without `bindings.ini` (`LARP_CONTROLS`, the Raw Input mouse look and `controls.ini`,
  `crates/larp-hle/src/modules/gameinput/mouse.rs`): gamingwithhomie, 6ad6d8778.

From the community repository gamingwithhomie/larp (GPL-3.0, the public mirror of larp with community PRs):
- PR #432 by Bruno Magalhães (brunofgmag), "Shaders: the tiled shadow programs translate exactly on 32-lane hosts"
  (commit 4f98d8ec0, itself ported from his earlier commit 077f9da): the six `CS_ShadowRenderTiledCascades*` /
  `MiscAlphaPPPC` programs moved from `Rule::LanePairs` to `STRIPPED_GONE`, and in `crates/larp-shader/src/ir.rs` the
  far-jump early-out, scalar phis followed by `without_skips(deep)` and parked pairs in reused lanes (`unspill`), with
  their tests (`ir/tests.rs`), and its `LOOPS_OPEN` list (`emit/by_hash.rs`), which opens the cautious half of
  the stall guard (ported from port/larp-homie) for those programs.
- PR #452 by ZerefDragnee1l, "skip 191ecaed66eea3b1 replacement on NVIDIA 616.x" (commit 3df749625): the NVIDIA driver
  version query (`Host::nvidia_driver_version`) and the skip in `shader_replace::apply`, narrowed to 616.x.
- PR #27 by yyc160, "Index outstanding DirectStorage destinations for pager reuse" (commit 9a25ae90e, merged as
  d5c2908ad; here 25304780c): `crates/larp-hle/src/modules/dstorage/destinations.rs`, the index of the queued reads'
  destinations the streaming pager asks (`destination_in_flight`), and its tests. The commit says it was
  AI-assisted; contributed under the repository's GPL-3.0.

From gamingwithhomie/larp 1.1.8 (the community fork's source, GPL-3.0), hand-ported:
- the audio decoder's sample-rate converter (`xapu.dll` `DECODE_CONVERT_OPUS` and `CONVERT_PCM`, the pitch ramp;
  `crates/larp-hle/src/modules/apu.rs`), which phone-call voices need: gamingwithhomie's larp.
- skipping the start-up movies (`LARP_SKIP_INTRO`, `LARP_SKIP_BINK`; `crates/larp-hle/src/modules/bink.rs`): written by
  C-GDev (fork PR 613, 75fe122c; the idea from XCL PR #1053), as carried in CuteBooty/victory-8gb,
  lobomfz/VIctory-xmem and gamingwithhomie's larp.
- `larp zip-logs` (`apps/larp/src/ziplogs.rs`): the zip writer and the text decoding from gamingwithhomie's larp;
  here every user, PC and profile name is taken out, and the launcher's logs are included.
- the XMA overlap carry across a voice's contexts (`xma::Carry`, `save_carry` / `resume_carry` in
  `crates/larp-hle/src/modules/audio.rs`; always on since the larp-dilih 1.2 audio below): gamingwithhomie's larp.
- short key taps kept until the title reads them (`crates/larp-hle/src/modules/gameinput/taps.rs`): gamingwithhomie's
  larp.

From gamingwithhomie/larp 1.1.11 (GPL-3.0), hand-ported:
- the title's TAA off under DLSS or FSR unless `taa` is set (`floor` in `crates/larp-hle/src/settings.rs`; opt-in
  with `LARP_BYPASS_GAME_TAA=1` since DelusionFix 1.5.2), `dlss::external_active`, and `dlss::answers` only with an upscaler there.
- DLSS history restarted after a dispatch that never reached NGX (`History` in `crates/larp-gpu/src/dlss.rs`).
- `LARP_KEPT_MIPS_MB`, a cap on kept mip levels (`crates/larp-gpu/src/mips.rs`; larp issue #889).
- `LARP_REFLEX_SLEEP=0`, Reflex markers without the driver's sleep (`crates/larp-gpu/src/reflex.rs`).
- a pipeline stream's last subobject read without its padding (`subobject_end` in `crates/larp-gpu/src/pipeline.rs`).

From gamingwithhomie/larp 1.2.0 (GPL-3.0), hand-ported:
- the water tiles' replacement shader `1aa247ed3653b616` (`CS_TransmissionVolumetrics_GenerateTiles`: water lit by
  local lights dark on 32-lane waves), its heap layout written in as our other replacements write it.
- kept mip levels held to a twenty-fourth of the card's target, 128 to 512 MiB (`kept_limit` in
  `crates/larp-gpu/src/mips.rs`; `LARP_KEPT_MIPS_MB` overrides, 0 keeps none).
- the host RAM floor for card copies (`LARP_HOST_RAM_FLOOR_MB`, default 768; `host_ram_ok` in
  `crates/larp-gpu/src/host.rs`), which 1.2.0 credits to Kelvaroq's 0091.
- its mouse and keyboard extras, rewritten for our bindings.ini (`crates/larp-hle/src/modules/gameinput/mnk.rs`): the
  pilot's-seat flight keys as a `Fly.` layer (`FlyAuto`; the aircraft scheme as upstream PRs #482 and #794 describe it)
  and `FlyMouse`; the puzzle drag (`LeftStickDrag`, `RightStickDrag`, `DragRange`); `LmbMelee` and `AdsSensitivity`,
  with the equipped weapon read (`equipped_weapon_hash`, `is_unarmed` in `crates/larp-hle/src/vehicle.rs`).
- its PS5 controller work, taken whole: `gameinput/playstation.rs` (on by itself while a PlayStation pad is
  connected, late ones too; the title's light bar; triggers released and motors stopped at every exit),
  `gameinput/ps5_trigger.rs` and `gameinput/haptics.rs` (USB actuator haptics), both of which 1.2.0 ports from
  lobomfz/VIctory-xmem#273, and the R2 throttle notch and PS5 rumble curve hooks from the title's PS5 build
  (`crates/larp-loader/src/vehicle_notch.rs`, `ps5_rumble.rs`). The launcher's PS5 controller options set
  `LARP_DS_TRIGGERS`, `LARP_DS_HAPTICS` and `LARP_DS_LIGHTBAR`.
- its shader translator fix for a scalar descriptor joined where lanes of a per-lane branch meet again
  (`split_join`, `joined_alike`, `with_split_joins` in `crates/larp-shader/src/emit/lower.rs`, the retries in
  `emit/mod.rs`): the branch is taken wave-wide where it can be, else the handle is each lane's own
  (`NonUniformResourceIndex`) instead of one lane's descriptor for all.
- the idea and format of its F10 settings export and import (`settings/share.rs`: one `.ini` with
  `[larp-settings]` format and version, nothing machine-specific), written anew for our menu and bindings.ini
  (`crates/larp-hle/src/settings/share.rs`, F10's Share page); the earlier launcher's Share page is no longer in the tree.

From cnf-extras (`public-package-7dec`, a patch against larp 67a25de, GPL-3.0-or-later), by MackarelGhost:
- `LARP_VIEW_SHAPES` (on; `0` off): views of per-frame memory named by a ring of slots with epochs instead of shapes
  kept for the run, so the shape table no longer fills at about minute 8 (`crates/larp-gpu/src/descriptor/setnames.rs`,
  its live mode only; `named_words`, `is_ring_named` in `descriptor.rs`; `stage::per_frame`).
- its hang and crash guards, on by default for `larp run` (`apps/larp/src/defaults.rs`; `LARP_DEFAULTS=off` applies
  none, `0` turns one off): `LARP_VIEW_FINISH_GUARD` (`apps/larp/src/heap_events/view_guard.rs`),
  `LARP_RECSET_GUARD` (`crates/larp-hle/src/recguard.rs`), `LARP_CARD_WAIT` (`crates/larp-gpu/src/host/cardwait.rs`),
  `LARP_HOOK_CATCH` (`crates/larp-hle/src/hookguard.rs`, the `guard` wraps in `apps/larp/src/hooks.rs`, the
  lock-free sites and caught routines in `crates/larp-loader/src/after.rs`, `crash_lines_from` in `crash.rs`) and
  `LARP_FEED_ON_STALL` (`crates/larp-hle/src/stallfeed.rs`, `our_wait_open` and the exit summaries in
  `crates/larp-gpu/src/stall.rs`). Taken as larp-dan (`larp-dan-src` of 2026-12-07) ported them, which matches the
  patch line for line where both have it.
- its copy group, on by default the same way: `LARP_COPY_SLABS=verify` and `LARP_ONE_MAKER`
  (`crates/larp-gpu/src/copyslab.rs`), `LARP_HEAP_AHEAD` (`heaps.rs`), `LARP_BUFFER_AHEAD` (`bufahead.rs`, its hooks in
  `shadow.rs` and `descriptor/host.rs`), with the report-only `LARP_HOST_STALL` (`hoststall.rs`), `LARP_VIEW_HOLD`
  (`viewhold.rs`) and `LARP_PLACE_LINE` / `LARP_PLACE_MOVE` (`cardmem/placeline.rs`) that its code calls; off
  unless set. Also as larp-dan ported them.
- `LARP_SEND_AS_PREPARED` (on by default the same way): a submission's lists sent to the card in groups as each is
  prepared (`crates/larp-gpu/src/host/sendprep.rs`, its marks in `host.rs`, `queue.rs`). As larp-dan ported it.
- `LARP_RECORD_SIDE` (on by default as cnf-extras' best flight ran it: `_PARTS=reserve`, `_POOLS=wide`): the title's
  render and recording threads kept on fast cores of their own, apart from its job pools, on a CPU with separate fast
  and slow cores; `_PARTS=priority,reserve` also raises their priority (launcher: Advanced > Recording threads)
  (`crates/larp-hle/src/modules/recordside.rs`, `placement.rs`, with `LARP_PRIORITY_BOOST` and `LARP_BULK_CORES`, off
  unless set).

From larp-dilih 1.2 (RicerBoy/DropItLikeItsHot's larp fork, GPL-3.0-or-later), by RicerBoy:
- the driver shader cache kept trimmed for the whole session: views mapped late are taken out once as they appear,
  and all of them again while free memory is under `LARP_DRIVER_CACHE_PRESSURE_MB` (3072)
  (`crates/larp-gpu/src/drivercache.rs`, `run`, `short_of_memory`).
- by way of larp-dilih 1.2, two GPU device-removed fixes from other larp forks, each its author's:
  - brunofgmag/larp (gamingwithhomie/larp PR #595), by Bruno Magalhaes (brunofgmag): empty texture heaps kept
    while the card has room instead of given back at once, after a late read of the title's in a heap given back
    removed the device (b776ea1bf; `crates/larp-gpu/d3d12ma/` changes marked `larp:`, `cardmem.rs`, `texheap.rs`).
  - java1202/larp (gamingwithhomie/larp PR #716), by java1202: oversized indirect dispatches split in four parts
    (780f73ff5, `indirect::SPLIT`).
  - Bad3r/larp (branch `linux-support`), by Bad3r: a released piece's queued uploads cancelled before its space
    rests (the `pieces.rs` part of d541cd53c), with its tests.
- BCPack's lanes on AVX2 (`crates/larp-formats/src/bcpack/avx2.rs`, the dispatch and tests in `bcpack.rs`;
  `LARP_BCPACK_SCALAR=1` turns it off), as larp-dilih 1.2 has them: ported there from DropItLikeItsHot e4d8ad75c
  (`DILIH_BCPACK_AVX2`), which ported readmet3xt-lab/foxhound's `lanes_slice_avx2`, `ModelTable` and
  `decode_symbol_model` (its 2262afb by Texbirds, "accelerate BCPack CPU decompression"; GPL-3.0).
- a stick held past half way no longer takes control from the keyboard again after a key took it back, only a
  stick newly pushed there (`with_stick`, `taken_by_pad` in `crates/larp-hle/src/modules/gameinput.rs`).
- the audio of larp-dilih 1.2, its `crates/larp-hle/src/modules/audio.rs`, `dsp.rs`, `apu.rs` and
- soft shadows left at default run at Low, where above it the soft-shadow pass leaves 16 x 16 blocky tiles; a value
  the player picks is kept, and F10 says "default (low)" (`floor` in `crates/larp-hle/src/settings.rs`).
  `crates/larp-formats/src/xma.rs` taken whole: an XMA frame read on across the end of its input buffer
  (`LARP_XMA_CARRY` now names this, on; `LARP_XMA_KEEP_DRY`; `xma::read_frame_across`), ported there from
  DropItLikeItsHot 4da900355 and 1fa25c727; the audio DSP's submissions in turn per stream (`dsp.rs`), from
  DropItLikeItsHot fba29a4a9 by fuzeofficial; the XMA2 overlap carry across a voice's contexts and phone-call
  audio, both gamingwithhomie's (1250552dd); and larp-dilih's own `LARP_AUDIO_GAIN`, `LARP_AUDIO_REVERB=0`,
  `LARP_XMA_PAD_END` and the once-a-minute audio line. The coprocessor table test no longer requires its
  spare entries to be distinct functions (our fat LTO may merge them).
- first-person view (`crates/larp-hle/src/firstperson.rs`, the `first_person` option, F7 or
  `LARP_FIRST_PERSON_KEY`, the camera selector's detour in `apps/larp` `hooks.rs`, `larp_game::hooks::FirstPerson`),
  as larp-dilih 1.2 has it: 93042a52c by Christopher Helmbold (PR #86 from SheppardX), with gamingwithhomie's merge
  fix 1d69211c2. The launcher's First-person view row is ours.

The card memory budget tip (`--card-budget`, the launcher's Card memory budget): from a community report on larp's
memory growth (Windows counts the card's cached textures against commit).

From Bellic (2026.12.07 source, GPL-3.0-or-later; its credits name CNF, gamingwithhomie, TrustNo1, Gimzzy, RicerBoy, Nerr,
Ocean Drive, DelusionFix, VIctory, ZiZc3, BlueHeisenberg, ACDevkit and contributors):
- the seven tiled shadow programs it runs with lane pairs (`by_hash/whole.rs` there, its issue #391), here behind
  `LARP_TILED_SHADOWS=pairs` and the launcher's Tiled shadows row for an A/B against the stripped form
  (`TILED_SHADOW_PAIRS` in `crates/larp-shader/src/emit/by_hash.rs`).

From affluentlizard (a patch shared on Discord, 2026-12-06), for blocky shadows of local lights with ray-traced local
shadows above low:
- the ray-traced local shadows' replacement programs (002e93a6cc2aa355, 0e64f14fae060d04, 559d9f0184e15fe3,
  96ccb14ef981fd85, dbdbf36298727135; their sources in `larp-shaders`): a tile's word that one lane writes to group
  memory and every lane reads is taken from the writing lane (`WaveReadLaneAt`) or behind a group barrier, where the
  console's lockstep wave needed neither;
- whole-wave rules for the deferred lighting pass (f0c91b4d2578f5bf) and the 64-lane local shadow trace pass
  (eb9a057a81d18c42) (`crates/larp-shader/src/emit/by_hash/whole.rs`).
  Not taken from the same patch: its plain-visibility atlas and frozen-tile changes, lane pairs for the rest of the
  tiled shadow programs (the stripped form here), and its shader-save and clean-up-pass tools.

From larp-frontier (v2026.12.07.03 source, GPL-3.0-or-later):
- DLSS frame generation's stuck check leaves out the time the game is not the foreground window, where Streamline
  shows one frame a present on purpose (`crates/larp-gpu/src/dlssfg.rs`).
- `LARP_EVEN_PACING=1` (launcher: Garage > Even frame starts): a frame never begins sooner than one interval after
  the last, not even to catch up after a late one, which frame generation showed as judder
  (`crates/larp-gpu/src/frame.rs`); by Zelbrad (VIda-LARP 6426a77), as larp-frontier ports it.
- the console sampler's secondary LOD bias (where the title puts its upscaler's bias) reaching the host sampler, so
  textures under DLSS/FSR are no longer sampled a level or two coarser (`level_bias` in
  `crates/larp-gpu/src/sampler.rs`, with its tests); by mythical, from larp-frontier 6d88d32 (GitHub larp 6c72989 by
  way of larp-xmem 255065e).
- a sampler heap's linear samplers past the title's slots kept, not overwritten with point samplers by the null fill
  (`null_fill_count` in `crates/larp-gpu/src/descriptor/host.rs`); by mythical, from larp-frontier effbb4b (GitHub
  larp #4133 by way of larp-xmem 989c4f8).

From GhostX 1.5.0 (git.gtahub.st/GhostX/GhostX, GPL-3.0-or-later), each from upstream larp:
- a save version's blob count written before its manifest and checked against it, so a manifest cut short by a
  crash is not taken (`BLOB_COUNT` in `crates/larp-hle/src/modules/xgamesave.rs`, larp #5264); and the move from the
  old save layout made whole or not at all, so a blob another program holds is not lost.
- a retired staged view's descriptor made null before its slot is given back (`null_for_retired`, `Drop for Kept`,
  the frame sets' drop in `crates/larp-gpu/src/descriptor/`, larp #5145).
- the DirectStorage store dropping what was queued when it fails to open (`stop_writing` in
  `crates/larp-hle/src/modules/dstorage/store.rs`, larp #3292).
- the title's fence wait as a short spin then `WaitOnAddress`, woken when the fence moves (`fence_wait` in
  `apps/larp/src/hooks.rs`, `crates/larp-gpu/src/fence.rs`; `LARP_OPT_FENCE_WAIT=0` off; larp #4477).

From thanos-larp v5.6.0 (LovelyCrybaby, GPL-3.0-or-later):
- the dynamic weather and season fix (`apps/larp/src/weather_dynamic.rs`, its sites in `crates/larp-game/src/hooks.rs`
  `Weather`; `LARP_WEATHER_FIX=0` off): by sov87 (github.com/sov87/larp-weather-fix 4a675df), as GimzzyLarp 4.5.1
  ships it and thanos-larp ports it.
- an XMA decoder's carried overlap kept at full precision, not clipped to 16 bits (`Carry` in
  `crates/larp-formats/src/xma.rs`), from larp #4912.
- a VALU result written to a scalar code past the machine's refused (`add_regs` in `crates/larp-shader/src/ir.rs`,
  larp #4293); a remembered "next page readable" answer forgotten after 4096 uses (`Answers` in
  `crates/larp-loader/src/console_insn.rs`, larp #4362).
- the alias pool at 4 GiB less a page (`ALIAS_PAGES` in `apps/larp/src/hooks.rs`), from larp #4585
  (gamingwithhomie).

From harp (hunch, the Dec 10 shared build's source, GPL-3.0-or-later):
- an XMA voice's decoder carry kept in memory of ours with a 16-byte token in the title's overlap buffer, instead of
  the carry written whole (up to 1,034 bytes) into a 256- or 512-byte buffer and over the next context's output ring
  (`Carries`, `save_carry`, `resume_carry` in `crates/larp-hle/src/modules/audio.rs`).

From larp-dan (`larp-dan-src` of 2026-12-07, GPL-3.0-or-later; its CREDITS names no author for it):
- the shallow-water simulation's set A zeroed on the card when the title clears it through CPU pointers that here
  point at readback buffers: no foam ring round the player from the start (`LARP_WATER_CLEAR=0` turns it off;
  `water_targets_a_clear` in `apps/larp/src/copyback.rs`, `texevents::zeroed` in `crates/larp-gpu/src/texevents.rs`).

From DelusionFix (DelusionalWizard/DelusionFix 1.5.2, GPL-3.0-or-later), by DelusionalWizard:
- title threads and the XMA decoder run with denormal floats flushed to zero, as on the console, so fading audio tails
  no longer slow the CPU down over a long session and crackle (`LARP_DENORMALS=keep` turns it off;
  `console_float_mode` in `crates/larp-hle/src/modules/placement.rs`).
- the snapshot pool capped at 64 MiB with oversized buffers refused and evictions dropped outside its lock, AVX2
  compares of changed runs (`changed_runs_avx2`, with its tests), idle upload arenas given back after 5 s
  (`Staging::trim`, taken whole into `crates/larp-gpu/src/staging.rs`; `trim_uploads` in `shadow.rs` and `heapfeed.rs`,
  called from the host's sweep), adjacent heap uploads coalesced into one copy (`Staging::try_extend`) and the
  announcement's no-overlap fast path (`heapfeed.rs`), from its 1.4.0.
- NVIDIA's static samplers made right after the device in one fixed order, and their places part of each pipeline
  blob's name, so a pipeline loaded from its blob in a later run samples through the right samplers: no blocky
  shadows or dark skin after a restart (`crates/larp-gpu/src/pipeline/samplers.rs`, taken whole, from its 1.5.2; the
  idea is Darner's (TrustNo1/Darner) and larpcity/larp #1008 and #1858).
- dynamic depth bias: a biased shadow pipeline is made without its bias where the host supports it
  (`D3D12_OPTIONS16.DynamicDepthBiasSupported`), the list setting the bias instead (`RSSetDepthBias`), so shadow
  passes with different biases share one pipeline (`host_raster` and `shadow_pipeline` in
  `crates/larp-gpu/src/pipeline/host.rs`, `draw.rs`), from its 1.5.2.
- ray tracing: UAV barriers on the structure and pool just written instead of on everything, the empty top level's
  and the miss counts' GPU addresses kept, and the structure map read under a shared lock (`uav_barrier_for`,
  `map_read` in `crates/larp-gpu/src/rt.rs`), from its 1.5.2.
- wave32 lighting and reflections (larpcity/larp #1691, by way of its 1.5.2): whole-wave rules for the shadow-mask,
  probe-fallback, irradiance-gather and clustered-light programs and two more idle-LDS programs
  (`crates/larp-shader/src/emit/by_hash/whole.rs`, `idle_lds_reads.rs`, with its test that no hash is listed twice),
  and the title's default TAA kept under DLSS or FSR. Its lane-pair rule for the tiled local-light shadows is not
  taken: here that stays behind `LARP_TILED_SHADOWS=pairs`.
- faster shader structuring (larpcity/larp #1769, by way of its 1.5.2): the boolean diagrams' hash-chained node
  table and direct-mapped `ite` cache (`crates/larp-shader/src/structure.rs`, taken whole) and the branch regions'
  flat post-dominator table (`branch_regions` in `crates/larp-shader/src/emit/lower.rs`).
- the pipeline blob writer's queue capped at 128 MiB and 1,024 jobs, an entry past them not written this run instead
  of the queue growing while the disk is slow (`crates/larp-gpu/src/pipeline/blobs.rs`; here `larp precompile`
  waits for room instead), from its 1.5.2.
- the title's watchdog fed for 120 s after its render phases are built, through the world's load (`LOADING_UNTIL` in
  `crates/larp-gpu/src/pipeline/make.rs`), from its 1.4.0.
- the swap chain made again when the title destroys the window it shows in (a white screen before; `IsWindow` at the
  present in `crates/larp-gpu/src/host.rs`), from its 1.5.0.
- frame generation inputs a list recorded and never submitted dropped at its reset or release (`discard_recording`
  in `crates/larp-gpu/src/dlssfg.rs`, `list.rs`), from its 1.4.0; the queue's `SuspendX` and `ResumeX`, the first
  settling what was sent (`queue.rs`); an ended thread's unused staging slots given back to the heap (`Drop for
  Mine`, `MINES` held weakly, in `crates/larp-gpu/src/descriptor/stage.rs`), from its 1.5.2.
- identical global barriers recorded once per batch (`dedup_globals`), and `LARP_SCOPED_COPY_BARRIER=1` (off by
  default): buffer-only copies wait on buffer, shader and copy stages instead of draining render targets and depth
  (`crates/larp-gpu/src/barriers.rs`, taken whole, with its tests), from its 1.3.2 and 1.5.2.

From the "skodar" build (`larp-827d868-skodar`, GPL-3.0-or-later), by Skodar, after Darner
(GPL-3.0) and the larp-framegen build:
- Skodar, a third frame generator: NVIDIA DLSS frame generation through Streamline's own swap chain, which shows and
  paces the generated frames (`crates/larp-gpu/src/skodar.rs`, `skodar/abi.rs`; `frame_generator = skodar`, launcher
  "skodar 2x/3x/4x"). Here also larp's RTX 40 multi frame generation unlock applied to Skodar's Streamline.

## Larp Swizz menu (F10 pages, `crates/larp-hle/src/swizz`)

- Native binding by each handler's own id and the per-frame script tick: the method of **ViceHook**
  by Ethan Aldrich (MIT), rewritten in Rust inside larp. larp detours `GET_GAME_TIMER` (ViceHook
  keeps `PLAYER_PED_ID`), so both run together.
- Features: the calls **Kerosene** (MIT, ACDevkit and contributors) makes and tested in game (god
  mode, wanted level, ragdoll, vehicle repair, densities, clock, clear area, nearby lists), and our
  own fire work (fire limit, fire time limit, no car fires, no chain explosions, wreck cleanup,
  bullet impact size, fire guard).

## Larp Swizz 1.2 (2026-12-14)

- **larp-frontier** (cuddlyblanket, GPL-3.0-or-later): the presentation options after Special K (`LARP_VSYNC`,
  drop late frames, `LARP_LATENT_SYNC`, `LARP_MAX_FRAME_LATENCY`: `crates/larp-gpu/src/presentsync.rs`, adapted);
  the hair tile shadows title patch (`apps/larp/src/hair.rs`); the static-geometry ray tracing flags that
  `LARP_RT_FAST_TRACE=3` follows (`crates/larp-gpu/src/rt.rs`).
- **SFL-Larp** (GPL-3.0-or-later): leaving the sun-shadow replacement out by default for correct hair and lighting
  (`LARP_NVIDIA_SHADOW_REPLACE=1` keeps it).
- **VODKA** (GPL-3.0-or-later): its shader translator, merged with ours (translator v2), the zero-copy DLSS
  sharpen path, card-time labels and native actions on mouse and keyboard.
- **Golden Hour** (SenorFinn, GPL-3.0-or-later): the HDR plane order at outputs under 4K and the unweighted
  interface alpha under HDR (`crates/larp-gpu/src/planes.rs`); the rain fix as it carried it.
- **Rain fix** (`apps/larp/src/weather_dynamic.rs`, `LARP_RAIN_FIX=0` off): from larp-dilih's 1.3 playtest by way
  of Golden Hour, made after **Universal Rain Fix** by KetcappDev.
- **Darner** (tyr0nsur, by TrustNo1, GPL-3.0-or-later): the HDR10 output (`crates/larp-gpu/src/hdr.rs`) that the
  F10 and launcher HDR rows turn on.
- **Reflex 2 Frame Warp** (`crates/larp-gpu/src/skodar.rs`, `framewarp.rs`) is ours, through NVIDIA Streamline's
  `sl.latewarp` plugin (NVIDIA's binaries, shipped in `bin/streamline` under `streamline-license.txt`).
- The launcher's source (`swizz-launcher/`) was recovered from the 1.1 `larpswizz.exe` after its updater's source
  was lost, and the HDR row added; it builds with the .NET SDK (`dotnet build swizz-launcher -c Release`).
- From fixafail/Legend v0.3.3 (GPL-3.0-or-later): the wave-wide local shadow classifier
  (`LARP_LOCAL_SHADOW_CLASSIFIER`, `emit/by_hash.rs`; larpcity/larp PR #2941 by BenjaminEmag, via
  RicerBoy/DropItLikeItsHot 3cce948) and its register-waterfall headers (`register_waterfalls`,
  `emit/mod.rs`, Legend a3be0e2); the lamp form of the local shadow atlas (writers' rules in
  `emit/by_hash/code.rs`, the seven replacement sources in `shaders/legend-lamp/`; larpcity/larp PR #3096
  by eipastel and #3958, zeldapkmn/larp-RT 60d5d4a16, Legend 29b7cee); the GI Ultra full-resolution
  reflection rules and their LDS (`LARP_GI_ULTRA_REFLECT_FIX`, `emit/by_hash/gi_ultra_reflect.rs`,
  `lds_bytes.rs`, `tests/reflection_cache.rs`, `tests/reflection_filter.rs`; zeldapkmn/larp-RT 60d5d4a16
  via DropItLikeItsHot 3cce948, Legend 1d9684a); the ballot-dword and lane-half fixes of `pairs.rs`
  (larpcity/larp #5604).
