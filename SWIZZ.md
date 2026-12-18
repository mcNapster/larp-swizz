# Larp Swizz 1.0

CNF's larp source of 2026-12-07 with swizz's changes. The `main` branch holds the earlier
fork of upstream larp; this branch (`cnf-swizz`, the default) is the current one. The built
package is in the release `v1.0`; its `SWIZZ.txt` is the player's guide.

## Turn on Windows Developer Mode

The driver's background shader recompiling is now off by default
(`crates/larp-gpu/src/host.rs`, `background_processing`). Windows only grants
`SetBackgroundProcessingMode` with Developer Mode on:

- Windows 11: Settings > System > For developers > Developer Mode: On
- Windows 10: Settings > Update & Security > For developers > Developer mode

Without it the call is refused and logged once, and the game runs as before.
`LARP_D3D12_BACKGROUND=on` leaves the background work to the runtime.

## Changes

- **1.6.1: rain beads, System page fixes** (2026-12-18): Rain Beads (`rain_beads`: game / upright / off,
  `LARP_RAIN_BEADS`, `crates/larp-shader/src/emit/rainbeads.rs`). The white dots are the fourth channel
  of the wet-weathering pass's normal-target write (`1 - b`, b the droplet amount), read as a flag by the
  lighting; off makes it 1, upright makes it `1 - b * clamp(4 z - 2)` for the normal's up part z, found
  by shape in the 64 `PS_TiledWeathering*_WET*` programs. Flattening the bead normals and scaling the
  amount were measured and changed nothing. Swizz preset sets upright (`settings/menu.rs`). F10 System:
  named profiles (`profiles/NAME.ini`), Restart starts one game, Quit ends at once
  (`modules/lifecycle.rs`), favourites and search on System rows. Debug: `LARP_SHADER_NAMES_OUT`,
  `LARP_SHADER_DUMP_MATCH` + `_DIR` (`crates/larp-gpu/src/pipeline.rs`), `crates/larp-shader/examples/dis.rs`.
- **1.6: smoother frame generation, supersampling, DLSS model, HDR settings, System page** (2026-12-18):
  Reflex frame limiter as a setting (`crates/larp-gpu/src/reflex.rs`, `reflex_limit`); supersampling
  (`supersample`: the output size times the factor, `crates/larp-hle/src/settings.rs`); DLSS model
  (`dlss_model`, `crates/larp-gpu/src/dlss.rs`); HDR peak, paper white, highlight mapping, white clip,
  per-channel (`hdr.rs`, `planes.rs`); F10 System: Restart game, profiles, console presets and the
  Swizz preset (`settings/menu.rs`); the heap pass's ordered index (`draw.rs`); the streaming pool
  raised on 14 GB+ cards (`pager.rs`, `hooks.rs`); join wake, off by default (`apps/larp/src/joinwake.rs`).
- **1.5: crash fix, picture controls, faster ray-tracing updates** (2026-12-17): `apps/larp/src/pool48.rs`
  grows the title's pool of 48-byte objects from 20,000 to 80,000 entries at title+0xcc83ec (heavy scenes
  filled it and crashed writing through null at title+0x4f3fc13; PengVIn PR 2583 found the same; 80,000 stays
  under the free list's 17-bit index and the maker's 0x5fffff bytes; `LARP_POOL48=off`). The Picture page
  gets `anisotropy` (off to 16x, forced on the title's trilinear samplers, `crates/larp-gpu/src/sampler.rs`),
  `vibrance`, `luma_sharpen`, `contrast` and `warmth` (live, `crates/larp-gpu/src/postfx.rs`). Bottom-level
  updates in place reuse the packed indices decoded for their structure (`crates/larp-gpu/src/rt.rs`,
  `LARP_RT_KEEP_INDICES`): RT build time 1.18 to 1.03 ms a frame on the tour. Soft and ray-traced local
  shadows above Low are noted clean in their help text.
- **1.4: new F10 menu and launcher look** (2026-12-16): F10 is a card in Larp Swizz green
  (`crates/larp-gpu/src/overlay/sheet.rs`, `crates/larp-hle/src/settings/menu.rs`): a bubble for each
  choice, switches, sliders with a default bubble, names coloured by when a change takes effect (yellow
  live, blue frame reset, red restart), a Favorites page (X, F or a row's star; `favorites.txt` beside
  settings.ini), search (`/`), the mouse (click, wheel, drag sliders, drag the heading to move it), the
  keyboard's keys beside the pad's buttons, Quit game on the System page (pressed twice), HDR outputs
  drawn in PQ / scRGB at the paper white. The launcher (`swizz-launcher/`) has tabs in a rail, drop-down
  lists, switches, sliders for numbers, a help box, and its About page credits everyone. Space is the
  handbrake while driving in the shipped bindings.ini (`Drive.A`; RB is shoot or the middle finger).
  Gravity and Peds Flee From You are gone (neither worked).
- **1.3.2: six more VODKA pixel replacements dropped** (2026-12-16): `2d0cace65bc05bb2` (hair strands),
  `64ea0f3428db6a24` and `6539386abadf88c7` (foliage to G-buffer), `43e24028d4a1faef` and `43fc2af1f70920f1`
  (deferred textured), `456f02b52910aabc` (composite indirect blend). VODKA retired them itself in 0.6.1
  (`retired_shaders.rs`): on NVIDIA their constant reads bypass the USER_ZERO fix (black objects, red foliage
  flicker, trees swapping models). Our translation runs instead. Tour 54.5 fps (1.3.1: 54.7).
- **1.3.1: no squares in lamp-lit haze** (2026-12-16): the package no longer ships the ready-made
  `bin\shader-replace\6697dff15287e544.compute.dxil` (the title's
  `CS_GatherRaymarchedLocalLightsClassified16`, which lights fog and haze by lamps in 16-pixel tiles).
  That file came with VODKA's replacements on 2026-12-11; it lit whole tiles of haze blown-out white or
  pink indoors (clubs, garages). Our own translation of the program now runs instead. Measured at the
  club: blown-out share of the screen 0.14 with the file, 0.035 without; tour 54.7 fps (was 53.0).
- **Larp Swizz name** (2026-12-08): the launcher is `larpswizz.exe` (was `larp-nerr.exe`; its
  settings stay in `%LOCALAPPDATA%\larp-nerr`), and the game window reads "Larp Swizz" with its
  fps line. Update zips made from now on carry `larpswizz.exe`.
- **DirectStorage oldest-first** (from SHADDER v9.0, `crates/larp-hle/src/modules/dstorage.rs`):
  queued reads start by age across queues, each batch's reads costliest first;
  `LARP_DSTORAGE_ORDER=fair` for the old order.
- **Bind-fast** (from larp-dilih 1.2.4.2 via SHADDER v9.0, `crates/larp-gpu/src/bindfast.rs`):
  a pipeline's binding is noted once per list instead of checked at each draw;
  opt-in, `LARP_BIND_FAST=1`.
- **DLSS reactive mask** (`crates/larp-gpu/src/dlss.rs`): the title's reactive mask is handed
  to DLSS (`LARP_DLSS_REACTIVE=reactive|transparency|off`, default reactive).
- **`LARP_LEAVE_OUT_BLEND=<lo>-<hi>`** (`pipeline/make.rs`): leaves out blended pipelines whose
  pixel shader hash starts in that hex range, and lists them in `bin\left-out-blend.txt`, to
  find a transparent effect's program by halving. Known issue it was made for: smoke, fire and
  hydrant spray sometimes draw as flat ovals or dark blobs and flicker, worse with more of them;
  the same in larp-dilih, so it is in the shared larp core and not yet found.

- **Hitches when driving into new areas** (2026-12-08, measured with `LARP_HITCH_LOG` on
  15-30 minute drives): a burst of streamed textures was set up inside one frame
  (`Host::texture_send`: 30-85 ms of preparing).
  - `crates/larp-gpu/src/mips.rs` `premake`: the host textures of queued mip ops are made on a
    worker as the ops are queued (1,000-2,600 a burst frame at ~12 us each had been made by
    `Host::mips_send` on the submitting thread). `LARP_MIPS_PREMAKE=0` turns it off.
  - `Host::mips_send`: the textures seen were searched linearly per op (quadratic in a burst);
    now a hash map.
  - `crates/larp-gpu/src/host.rs` `mirror_all`: a drain's mirrors made once per handle
    (1,200-9,000 a burst frame). `LARP_MIRROR_THREADS` splits them over threads (default 1: 4
    threads were slower, contending on the heap's locks).
  - `crates/larp-gpu/src/bufahead.rs`: ranges over the frame cap are held for the next frame
    instead of dropped; caps 256 copies / 128 MB a frame, 384 MB idle (were 32 / 32 / 128).
  - Slow preparing frames: about 5.4 a minute (up to 85 ms) -> about 1 a minute (mostly 20-35 ms).
- **`LARP_HITCH_LOG=<ms>`** (`crates/larp-gpu/src/hitch.rs`): a line per frame over `<ms>`
  with its preparing stages (`submitzones`), `texture_send` parts, pipeline waits, copies and the
  card's time per frame (`cardzones`, start and close stamps only), and a summary by cause.
- **`LARP_INPUT_SCRIPT` `go <file>`** (`crates/larp-hle/src/modules/gameinput/script.rs`): `g`
  steps count from the moment that file appears, for scripted benchmarks after loading.
- **Shader optimization: loop hoisting** (`crates/larp-shader/src/emit/bitcode/opt.rs`, `HOIST`,
  on by default). Reads in a loop's header that have no effect (handles, constant buffer loads,
  resource sizes, constant tables, and reads of buffers the program cannot change, such as the
  host's own descriptor tables) whose operands all come from outside the loop move to the block that only enters the loop, so they run once instead of
  every pass. In the most expensive compute shader the descriptor lookups (two dependent reads
  plus a heap handle) left its loop: 1.67 -> 1.45 ms. Validated against all 19,054 shaders of
  the title with dxil.dll: the same validator results as without it. `LARP_SHADER_OPT=127`
  turns it off; `511` (`HOIST_ALL`) lifts effect-free arithmetic too, as the first version did. Changes the translator's sources, so the shader cache is rebuilt once.
- **Driver background recompiling off by default** (above).
- **Local-light shadows** (2026-12-08): GIMZZY's `Rule::WaveWide` for `0x2620618869072a85`
  (CS_RTConstantCostShadowsTileClassificationNormalCones) is left out again
  (`by_hash/whole.rs`): on an RTX 4090 / 621.47 it gave 16 px black squares and large dark areas
  that followed the camera angle; without it the shadows were clean. The tiled shadow programs
  take lane pairs by default (`by_hash.rs` `tiled_shadow_pairs`; `LARP_TILED_SHADOWS=stripped`
  for the other form). `LARP_RULE_OFF=<hash>[,...]` (`by_hash.rs` `rule_off`) drops named
  programs' whole-program rules for A/B tests (only their translations change).
- **NVIDIA stale root constants** (2026-12-08): from larp-dilih 1.2.4 / larpcity/larp#2811 (cafeoh).
  On NVIDIA, graphics stages add a host dword of 0 (`USER_ZERO`, `0x10a`) to every user-data row
  (`lower.rs` `user_at`, `user_zero_wanted`), so the driver cannot fold the row; the shader cache
  keys on it; `LARP_NV_USER_ZERO=0` turns it off.
- **Reverb convolver**: upstream larp #1824's 1024-point real-FFT engine
  (`crates/larp-hle/src/modules/dsp/fft.rs`, `dsp.rs` `conv`), the old engine kept as the
  test reference (`matches_the_engine_it_replaced`, 1 to 40 partitions, < 1e-4).
- **Render scale** 0.9 / 0.85 / 0.8 / 0.75 between DLAA and Quality (F10 menu, launcher);
  the launcher picks 0.8 on 20 GB+ cards (`crates/larp-game/src/settings.rs`, `launcher/`).
- **Button prompts `Prompts = both`**: each Xbox button keeps the title's picture and gets the
  bound key in a small cap above it (`crates/larp-hle/src/prompts/both.rs`; launcher Controls page).
- **Ports**: descriptor slot race (#1735), stale heap caches (#1836), and from upstream v1.2.4
  #2322 (atom-table first-frame hang), #2161 (stale .tmp cache files), #1984 (DirectStorage
  command capacity), #1730 (UTF-16/ANSI settings.ini); `LARP_CAPTURE_FULL` for full-size captures.
- `crates/larp-shader/examples/dump.rs`: translates container files to DXIL for `dxc -dumpbin`.
