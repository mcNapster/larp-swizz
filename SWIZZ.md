# larp-swizz: CNF fork

CNF's larp source of 2026-12-07 with swizz's changes. The `main` branch holds the earlier
fork of upstream larp; this branch is the CNF-based one. The built package is in the release
`v2.0-cnf`; its `SWIZZ.txt` is the player's guide.

## Turn on Windows Developer Mode

The driver's background shader recompiling is now off by default
(`crates/larp-gpu/src/host.rs`, `background_processing`). Windows only grants
`SetBackgroundProcessingMode` with Developer Mode on:

- Windows 11: Settings > System > For developers > Developer Mode: On
- Windows 10: Settings > Update & Security > For developers > Developer mode

Without it the call is refused and logged once, and the game runs as before.
`LARP_D3D12_BACKGROUND=on` leaves the background work to the runtime.

## Changes

- **Shader optimization: loop hoisting** (`crates/larp-shader/src/emit/bitcode/opt.rs`, `HOIST`,
  on by default). Instructions of a loop's header that have no effect (and reads of buffers the
  program cannot change, such as the host's own descriptor tables) whose operands all come from
  outside the loop move to the block that only enters the loop, so they run once instead of
  every pass. In the most expensive compute shader the descriptor lookups (two dependent reads
  plus a heap handle) left its loop: 1.67 -> 1.45 ms. Validated against all 19,054 shaders of
  the title with dxil.dll: the same validator results as without it. `LARP_SHADER_OPT=127`
  turns it off. Changes the translator's sources, so the shader cache is rebuilt once.
- **Driver background recompiling off by default** (above).
- **Lamp and car-light shadow blocks**: `0x2620618869072a85`
  (CS_RTConstantCostShadowsTileClassificationNormalCones) takes `Rule::WaveWide`
  (`crates/larp-shader/src/emit/by_hash/whole.rs`, from GIMZZY V4.0.4).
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
