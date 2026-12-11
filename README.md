# Larp Swizz

**Version 1.1** (2026-12-11). Larp Swizz is CNF's larp with swizz's fixes for stutter, hitches,
shadows, audio and NVIDIA cards, plus fixes ported from many other larp forks (see Credits at the
bottom). `SWIZZ.md` lists the 1.0 changes, `docs/SWITCHES.md` the `LARP_*` switches.

A compatibility layer that runs an Xbox Series title natively on Windows from files the user
supplies.

**This repository contains no game files, code or assets.** You need your own copy of the game.
It is not affiliated with or endorsed by the game's developer or publisher.

## Install and play

1. Download the package from the [latest release](../../releases/latest) and extract it anywhere
   (not inside the game's folder).
2. Start `larpswizz.exe`. On the **Play** page, point it at the game's `game_scarlett_master.exe`
   once, pick a resolution and Window or Fullscreen (borderless).
3. Recommended: on the **Swizz** page, turn on Windows Developer Mode (one admin prompt). It lets the
   build stop the graphics driver's background shader recompiling, which costs frames while you drive.
4. Press **START**. The first start prepares shaders and pipelines (several minutes); later starts
   only prepare what changed.
5. In game: F10 opens the settings menu, F9 the performance panel, F5 the Kerosene menu.

Saves and settings stay in the extracted folder (`data\`). To update, extract a new release over the
old folder (or into a new one and move `data\` and `cache\` over).

Requirements: Windows 10/11 x64 and an NVIDIA RTX card with a current driver (tested on an RTX 4090).
AMD cards get FSR 4 / FSR 3.1 upscaling and FSR frame generation automatically; not tested here.

## The launcher

The old launcher is gone: `larpswizz.exe` is now Larp Swizz's own launcher (black and green, five
pages). Its settings are in `LarpSwizz.ini` beside it.

- **Play:** the game's exe, resolution (your screen's size first), Window or Fullscreen (borderless),
  Xbox Series X or S, DLSS preset (M, L, K, J), and which sharpener DLSS uses (NIS or CAS).
- **Graphics:** every option of the game's `settings.ini`, with what each one does. Upscaler, render
  scale (Upscaler mode: DLAA, 0.9 down to Ultra Performance), sharpening, frame generation and so on.
- **Swizz:** Windows Developer Mode, Kerosene on or off, bind-fast, the hitch logger, the weather fix,
  the sharp window (see below), the particle mask for DLSS and FSR, shader preparation, owned add-ons.
- **Tools:** prepare shaders now, open the logs, zip the logs for a bug report (your Windows user name
  taken out), desktop shortcut, and a box for extra `LARP_*` test switches.
- **About:** version and credits.

The last three runs' logs are kept: `logs\play.log`, then `play.log.1` to `play.log.3`.

## What's new in 1.1

**Smoother play**
- A freeze in windowed mode is fixed. During play the mouse could catch the edge of the window and
  resize it, and Windows then spent a second or more redrawing the window frame while the game
  waited. The game window no longer has a resize border (`LARP_WINDOW_RESIZE=1` brings it back).
- Freeze catcher: when no frame comes for 0.5 s, every thread's position goes to `play.log`, so a
  freeze says what it waited on (`LARP_FREEZE_STACKS_MS`, 0 off). A window log records window size,
  focus and display changes, and any window message that took 100 ms or more (`LARP_WINDOW_LOG=0` off).
- The game's fence wait sleeps until the card is done instead of spinning a CPU core (larp #4477,
  `LARP_OPT_FENCE_WAIT=0` off).
- DirectStorage decompression through libdeflate (`LARP_LIBDEFLATE=0` off), and texture readers on
  several threads (larp #4258).

**Picture**
- Sharper textures under DLSS and FSR: the game's upscaler texture bias now reaches the card, where
  before textures were sampled one or two levels blurrier than the game asks (from larp-frontier).
- Smooth texture filtering kept where some sampler slots had been turned into blocky ones.
- Skodar frame generation gets the game's real camera: no more smearing under car bumpers.
- Particle mask (Swizz page, test): the game gives the upscaler no mask for smoke, fire and spray, so
  they were blended with old frames into blobs. Larp Swizz now makes one, for DLSS and FSR. "Show the
  particle mask" tints what it covers magenta, to check it.
- Ray Reconstruction: reflections by view angle (Swizz page, test).
- DLSS presets M and L (DLSS 4.5).
- Sharp window (Swizz page, test, `LARP_DPI_AWARE=1`). At a Windows display scale above 100 %,
  Windows stretches the game's window like a picture: softer, and never shown straight to the
  screen. With this on, the window uses the screen's real pixels. It then looks smaller, so pick a
  bigger resolution to match.
- 5120x2160 and other screen sizes in the launcher; fullscreen (borderless) from the start.

**Sound**
- Crackle in another voice fixed: a decoder's carry-over audio (up to 1,034 bytes) was written into a
  256 or 512-byte buffer and over the next voice's audio. Now 16 bytes go there (from harp).
- No click where two pieces of loud audio meet: the carried audio is kept at full precision, no longer
  clipped to 16 bits (larp #4912).

**World**
- Weather fix, on by default (Swizz page): weather a mission or script left stuck is released, missing
  seasonal weather types are mapped, and the season follows the story. By sov87, as GimzzyLarp ships
  it. Game build 1.0.2.1 only; nothing is changed if the game's code differs.

**Saves and stability**
- A save cut short by a crash is no longer loaded half-made: the last complete one is (larp #5264).
  Moving saves from the old layout is now all or nothing, so no file is lost.
- Crash fixes from upstream larp:
  - retired graphics descriptors made null (#5145);
  - the DirectStorage store drops its queue when it cannot open (#3292);
  - a bad scalar register in a shader refused (#4293);
  - remembered "page readable" answers expire (#4362);
  - a 4 GiB alias pool, for 4K and wider screens at ultra (#4585).
- Shader translator fixes: reciprocal rounding (#3251), signed overflow flag on scalar add and
  subtract, half-float conversion rewritten (checked on all 2^32 inputs), cube map LOD clamp (#3832).
- Video memory budget fix (PR 727) and a 9.5 GiB shared-memory threshold.

## Fire, smoke and frame rate

Heavy fire and smoke is the hardest thing for this build. Measured on an RTX 4090: the card's time per
frame went from about 30 ms to about 38 ms under heavy fire, and smoke could break up into blobs and
stutter. Two things help:

1. **Particle mask** (launcher, Swizz page). It keeps smoke, fire and water spray from blending into
   blobs with DLSS or FSR.
2. **Kerosene's fire settings** (F5 > World). They keep the amount of fire in check:
   - **Fire Limit** (Off, 5, 10, 20, 40 fires): no more than that many fires within 100 m of you. Past
     the limit the farthest are put out first (checked twice a second). 20 is a good middle.
   - **Fire Time Limit** (0 to 30 s, 0 = off): how long fire and explosions may last, smoke and debris
     included. The ground around you (80 m) is watched in 20 m squares. A square's fire goes out that
     long after it first burned, its smoke fades as a fire burning out does, and what is left is
     cleared 5 s later. 10 to 15 s keeps fights looking right and the frame rate steady.
   - **No Car Fires** (on or off): cars around you (100 m) and yours don't catch fire, so no burning
     engines or petrol tanks. Those were the biggest source of fire and smoke in testing. Explosions
     still happen. Off: they can burn again.
   - Weapons > **Impact Effect** (Incendiary, Explosive) starts fires on purpose, for testing.

   Each of these writes a line to `mods\ViceHook.log` when it acts.

The fire settings are a change to Kerosene (MIT, by ACDevkit). The patch is in
`mods/kerosene/kerosene-swizz.patch`.

## My settings (swizz)

RTX 4090, Ryzen 7 9800X3D, 5120x2160 screen at 125 % scaling. These are what I play with now. They're
a starting point for a strong PC, not a rule.

**Launcher**
- Play: 3440x1440, Fullscreen (borderless), Series X, DLSS preset M, sharpener NIS.
- Swizz: Developer Mode on, Kerosene on, bind-fast on, hitch logger on, weather fix on, particle mask
  on (show off), shader preparation on.

**Graphics (settings.ini)**
- Frame rate 60, upscaler `dlss-rr`, upscaler mode balanced, sharpening 1, manual mip bias -0.5.
- Frame generation 3x with `skodar`, `dlss_mfg_unlock = on`, Reflex boost.
- Texture detail full, textures, lighting, volumetrics, particles, tessellation, subsurface scattering,
  decals, POM, hair, fur, timecycle and every max-texture option at ultra.
- Shadows (directional, local, soft, grass), global illumination, reflections, mirrors and water at
  high.
- Ray-traced local shadows low, ray-traced LOD light shadows off, ray-traced dynamic shadows off.
- Exposure +0.5, motion blur on (limit 4), VRS off, map MSAA on.

## Known issues

- Heavy fire and smoke still costs a lot of frame rate (see above).
- In windowed mode at a Windows display scale above 100 % the picture is stretched by Windows unless
  the sharp window option is on.
- `ISSUES.md` lists older reports from the builds this one is based on.

## Building

Requirements: Windows 10/11 x64, Rust (pinned in `rust-toolchain.toml`), a C++17 compiler, and `dxc`.

The replacement shaders' sources are not in this tree (`docs/asset-policy.md`): the build compiles the
ones in the `replace` folder of `LARP_SHADERS_DIR` (`.cargo/config.toml`), and what is already compiled
in `target\shader-replace` stays.

```powershell
cargo build --release -p larp
.\scripts\build-launcher.ps1      # target\launcher\larpswizz.exe (swizz-launcher\)
target\release\larp.exe run <game dir>\<the title's exe> --execute
```

`scripts\package-testers.ps1` makes the release package.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE). Third-party code keeps its own license (listed in
`CREDITS.md`).

## Credits

Larp Swizz stands on the work of many people. `CREDITS.md` names every change, where it came from and
who wrote it. In short:

- **larp** by **CNF**, the base of this build, itself based on **VIctory** by **Marvisak** and its
  contributors.
- The larp community: **gamingwithhomie/larp** and **LarpCity**'s contributors, whose fixes are named
  by issue number above.
- **DropItLikeItsHot / RicerBoy** (larp-dilih and the DILIH launcher the earlier launcher came from),
  **MackarelGhost** (cnf-extras), **Bellic**, **affluentlizard**, **Nerr**, **Darner** by **TrustNo1**
  (mouse and keyboard), **SHADDER** by **shadder6**, **Gimzzy**, **AvixWinner** (larp-winner),
  **Yahiake**, **Skodar** (Skodar frame generation), **DelusionalWizard** (DelusionFix), **hunch**
  (harp), **cuddlyblanket** and **mythical** (larp-frontier), the **GhostX** authors,
  **LovelyCrybaby** (thanos-larp), the larp-dan authors, and **sov87** (the weather fix).
- **ACDevkit** and the Kerosene contributors for **Kerosene** (MIT), with ViceHook.
- **[XCL](https://github.com/ivall/xcl)** by ivall (a reference only; nothing copied).
- Third-party libraries: AMD D3D12 Memory Allocator and FidelityFX CAS, NVIDIA Image Scaling (MIT),
  libdeflate (Eric Biggers, MIT), and NVIDIA DLSS / Streamline and AMD FidelityFX runtimes, which the
  package ships as their vendors allow.
