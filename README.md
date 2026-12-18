# Larp Swizz

**Version 1.6.1** (2026-12-18). Larp Swizz is CNF's larp with swizz's fixes for stutter, hitches,
shadows, audio and NVIDIA cards, plus fixes ported from many other larp forks (see Credits at the
bottom). A Frankenstein build, and proud of it. `SWIZZ.md` lists every change, `docs/SWITCHES.md`
the `LARP_*` switches.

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
5. In game: F10 opens the settings menu (mouse, keyboard or pad), F9 the performance panel, F5 the
   Kerosene menu.

Saves and settings stay in the extracted folder (`data\`). To update, extract a new release over the
old folder (or into a new one and move `data\` and `cache\` over).

Requirements: Windows 10/11 x64 and an NVIDIA RTX card with a current driver (tested on an RTX 4090).
AMD cards get FSR 4 / FSR 3.1 upscaling and FSR frame generation automatically; not tested here.

## The launcher

`larpswizz.exe` is Larp Swizz's own launcher ("Florida Man on PC"), in black and green: tabs along
the top, each setting on its own row with its control at the right end, and a box at the bottom that
says what the setting under the mouse does. Its settings are in `LarpSwizz.ini` beside it.

- **Play:** the game's exe, resolution (your screen's size first), Window or Fullscreen (borderless),
  Xbox Series X or S, DLSS preset (M, L, K, J), which sharpener DLSS uses (NIS or CAS), and HDR, as
  drop-down lists.
- **Graphics:** every option of the game's `settings.ini` as a drop-down list (number options such as
  sharpening as sliders), with what each one does.
- **Swizz:** switches for Windows Developer Mode, Kerosene, bind-fast, the hitch logger, the weather
  fix, the sharp window, the particle mask and shader preparation; owned add-ons.
- **Tools:** prepare shaders now, open the logs, zip the logs for a bug report (your Windows user name
  taken out), desktop shortcut, and a box for extra `LARP_*` test switches.
- **About:** what this build is, and credits to everyone whose work is in it.

The last three runs' logs are kept: `logs\play.log`, then `play.log.1` to `play.log.3`.

## What's new in 1.6.1

**Rain beads**
- New **Rain Beads** row (F10 > Screen): *game*, *upright* or *off*. In rain the game draws beads on
  cars, leaves, grass and skin that come out as hard white dots. *Upright* takes them off every
  surface that does not face up (car doors, sides and backs, most leaves) and keeps them on ground and
  roofs, so puddles and wet road reflections stay. *Off* takes them off everywhere, but the game marks
  puddles and night road reflections the same way, so some of those go too. Takes effect at the next
  start; only the 64 wet-surface shaders are translated again. The Swizz preset sets *upright*.

**F10 System page**
- **Save profile** takes any number of profiles with names you type (+ New, Enter saves, Esc cancels);
  **Load profile** lists every saved profile, then the presets.
- **Restart game** starts one game however many times it is pressed; **Quit** closes at once (about
  1.5 s, was 8).
- System rows can be favourites and show in search.

## What's new in 1.6

**Smoother frame generation**
- New **Reflex frame limiter** row (F10 > Picture, and the launcher). With frame generation on, the
  game's own frame-rate cap does not hold: at a 40 cap its frames still came 18 to 28 ms apart, so
  the generated frames between them were spaced unevenly. With the limiter on they came a steady
  25.0 ms apart. For the smoothest picture pick a cap your card always reaches, for example 40 with
  3x frame generation (120 shown) on a 120 Hz or faster screen.

**Sharper picture options**
- **Supersampling (DSR)**: off, 1.78x, 2.25x or 4x, the same steps as NVIDIA's DSR. The game draws
  a bigger picture than your Resolution and shows it shrunk to it, so thin lines, car liveries,
  fences and far detail hold together. It costs about as much as the bigger picture; with DLSS, a
  lower Upscaler mode keeps it down. 3440x1440 with 2.25x and DLSS Performance is a good mix on a
  strong card. Takes effect at the next start.
- **DLSS model**: K, L or M (default M). M is the sharpest on thin lines, K a little softer and
  steadier. Changes live.
- Tip: **Upscaler sharpening** at 1 makes thin lines jagged and edgy. Keep it off or at 0.2 to 0.3,
  and use **Detail sharpening** (Picture page) at 0.25 if you want more bite.
- Tip: **Vehicle detail bias** and **Texture level bias** are sharper below 0 (-1), blurrier above.

**HDR settings** (F10 > Picture, and the launcher's Play page)
- Peak brightness, HUD paper white (live), RenoDX-style highlight mapping, white clip, and per-channel
  or by-brightness tone mapping.

**F10 > System**
- **Restart game**: closes the game and starts it again as it was launched, for the settings that
  take effect at the next start. Shaders come from the cache, so it is about as quick as a normal
  start.
- **Save profile / Load profile**: three slots of your own, the console presets (Series X / PS5,
  PS5 Pro, Series S, from the datamined per-console settings) and **Swizz**: my own settings. Loading
  Swizz keeps your resolution, your HDR screen's brightness and the card-specific options.
- Texture filtering and HDR peak brightness now change live.

**Faster**
- A per-frame pass over about 70,000 watched memory ranges now looks only near each change: its
  gathering went from 2.9 ms to 0.05 ms of CPU a frame.
- Cards with 14 GB or more get a bigger texture streaming pool (up to 12 GB, after larp-more-better's
  12 GB pool); `LARP_STREAM_POOL=off` keeps the game's own.

**Settings notes**
- **Ray-traced local shadows** (lamp shadows): with it on, cars and people cast no shadows under street
  lamps at night. Keep it **off** for now (the Swizz preset does); the lamps then use the game's
  ordinary shadow maps and everything is grounded again.
- Async compute was measured again and is still much slower here (47 fps against 55 to 57), so it
  stays off.

## What's new in 1.5

**A crash fix**
- Long, heavy scenes (police chases, many fires and explosions) could crash the game: it keeps a
  fixed pool of 20,000 small objects, and when that fills up several threads write through an empty
  address at once. larp now sizes the pool at 80,000 entries as the game starts (the same fix as
  PengVIn's; `LARP_POOL48=off` leaves the game's size).

**New picture controls (F10 > Picture, and the launcher's Graphics page)**
- **Texture filtering**: off, 2x, 4x, 8x or 16x anisotropic filtering, so roads, floors and walls at
  a slant stay sharp further away. It cost nothing on an RTX 4090. Applies fully at the next start.
- **Vibrance**, **Detail sharpening**, **Contrast** and **Warm / cool**: change live while you play,
  applied to the finished picture before the interface. All at 0 leaves the picture as it was.

**Faster ray tracing**
- When the game updates a ray-tracing structure in place (about 300 times a frame), larp reuses the
  triangle data it already decoded for that structure instead of decoding it again: about 700 fewer
  small GPU passes a frame, and the ray-tracing build time went from 1.18 to 1.03 ms a frame
  (`LARP_RT_KEEP_INDICES=0` turns it off).

**Settings notes**
- Soft shadows and ray-traced local (lamp) shadows above Low are clean now: the blocky tiles came from
  the replacement shader removed in 1.3.1. Lamp shadows on High cost about 1 % on the downtown test.
- Draw distance (`lod_scale`) measured: 1 = +1.5 % fps, 1.5 = the middle, 2 = -3 %. Grass distance 2
  costs about 2 %.

## What's new in 1.4

**A new F10 menu**
- A card in Larp Swizz green. Every choice is a bubble you click, on/off settings are switches, and
  number settings are sliders with a **default** bubble (showing the number the game uses).
- A setting's name is coloured by when a change takes effect: **yellow** at once, **blue** after a
  frame reset, **red** at the next start, **orange** when an environment variable fixes it.
- **Favorites** (the first page): X on the pad, F on the keyboard, or a row's star adds or takes out
  a setting, from any page. Kept in `favorites.txt` beside settings.ini.
- **Search**: `/` or a click on the box, then type; the results come from every page.
- **Mouse**: click tabs, rows, bubbles, switches and buttons, drag sliders, scroll with the wheel,
  and drag the heading to move the menu. The cursor shows as the menu opens.
- Left and Right change a value at once (a setting that resets the frame waits until you stop
  pressing). The footer shows each pad button with its key (A / Enter, B / Esc, X / F, LB RB / Tab).
- **System** page (was Share): export and import settings, and **Quit game** (press it twice).
- On an HDR screen the menu is drawn in HDR at the game's paper white, so its colours are right.

**Controls**
- Space is the handbrake while driving in the shipped `bindings.ini` (`Drive.A = Space`). In the
  game's default layout the handbrake is A; RB is shoot, or the middle finger with no weapon out.
  If you keep your own `bindings.ini`, change `Drive.RB = Space` to `Drive.A = Space`.
- Gravity and Peds Flee From You are gone from the World page (neither worked).

## What's new in 1.3 (1.3.1, 1.3.2)

- Burning trees no longer leave stretched slabs in the sky: vertex and mesh loops that wait on a
  whole wave get the same iteration limit as compute ones.
- Ported from Legend v0.3.3: the local-shadow classifier, the lamp shadow-atlas fixes and the GI Ultra
  reflection fix.
- **1.3.1**: no blocky white or pink squares in lamp-lit haze indoors (clubs, garages). One shader
  replacement that came with VODKA's files (`6697dff15287e544`, the lamp-lit fog) is removed; VODKA
  retired it too.
- **1.3.2**: six more VODKA pixel-shader replacements (hair, foliage, textured objects) are removed,
  as VODKA did in its 0.6.1: on NVIDIA cards they skip a fix of the translator.

## What's new in 1.2

Every change was measured on an RTX 4090 with a moving test (on foot through nine places, 11 s each)
and checked by screenshots; what made the game slower or changed the picture was left out.

**Faster ray tracing**
- Static scenery is ray traced with the fast-trace flag and the top level built for speed
  (`LARP_RT_FAST_TRACE=3`, the default; 0 off). About +1 fps.

**Frame generation**
- **Reflex 2 Frame Warp** with Skodar frame generation: each shown frame is turned to the camera's
  newest position just before it reaches the screen, so turning feels more direct. On by default,
  through NVIDIA Streamline's `sl.latewarp` (in `bin\streamline`); `LARP_REFLEX2=0` turns it off.
- No more smear after a teleport or a camera cut: a camera jump of more than 5 m resets frame
  generation's history, and Frame Warp skips cuts.
- Reflex no longer adds its own sleep while Skodar's frame generation runs: higher, evener frame
  rates at 3x (`LARP_REFLEX_SKODAR_SLEEP=1` brings it back).

**Picture**
- **HDR**: a new row on the launcher's Play page and in F10 (Picture). HDR10 output on an HDR screen,
  with Windows' "Use HDR" on; read when the game starts. Two HDR fixes from Golden Hour: at an output
  under 4K (2560x1440, 3440x1440) the game's 10-bit picture now goes first, where the interface's
  8-bit plane made the window SDR; and faint interface edges are no longer far too bright.
- Correct hair and lighting: the sun-shadow shader replacement is left out by default (from
  SFL-Larp; `LARP_NVIDIA_SHADOW_REPLACE=1` keeps it), and hair takes the tiled shadows again (title
  patch from larp-frontier; `LARP_HAIR_TILE_SHADOWS=off`).
- A palm frond stretched into a spike near the boat ramp at some angles: VODKA's foliage mesh
  replacements are out again.
- Shader translator merged with VODKA's (translator v2); DLSS writes straight into the sharpener's
  input (no copy).

**World**
- **Rain fix**: rainy weather types that pointed at a rain preset with no rain get their kind's
  rainy one, so rain clouds bring rain (45 of the game's 168 weather types; `LARP_RAIN_FIX=0` off).
  After KetcappDev's Universal Rain Fix, by way of larp-dilih and Golden Hour.

**Presentation options** (off by default, from larp-frontier after Special K)
- `LARP_VSYNC=1..4` (V-Sync at a part of the refresh rate, late frames dropped),
  `LARP_LATENT_SYNC=1` (frames paced to the screen's scan-out without V-Sync's queue),
  `LARP_MAX_FRAME_LATENCY`.

**Controls and menus**
- F10 Controls and Screen pages; mouse and keyboard through the game's native actions (VODKA);
  DualSense light bar (`LARP_DS_LIGHTBAR`).
- About 30 performance and stability fixes from upstream larp (descriptor, buffer object, copy and
  input paths).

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

## The F10 menu

F10 opens and closes it; while it is open the game gets no input. Pages: **Favorites**, **Picture**
(the game's settings, plus texture filtering, vibrance, detail sharpening, contrast and warm / cool), Larp Swizz's **Perf**, **Player**, **Vehicle**, **Screen** and **World**,
**Controls** (your `bindings.ini` keys, changed in the game), **System** (profiles, presets, restart, quit) and
**Untested** (settings the game reads whose effect on PC is not known). The Larp Swizz pages run inside
the game through its own script functions, called straight from larp (no extra DLL), with or without
Kerosene loaded; their choices are kept in `swizz.ini` beside settings.ini.

| | Pad | Keyboard | Mouse |
|---|---|---|---|
| Move | D-pad, left stick | arrows | hover, wheel |
| Change | Left/Right, A | Left/Right, Enter | click a bubble, switch or slider |
| Favorite | X | F | click the star |
| Page | LB, RB | Tab, Page Up/Down | click a tab |
| Search | | `/` | click the box |
| Close | B | Esc | |
| Move the menu | | | drag the heading |

- **Perf**: Smoke Opacity (100 / 75 / 50 / 25 %, or Auto: thinner only while the frame rate drops below
  your normal), Smoke Distance Fade (far smoke dissolves), Fire Guard (watches the frame rate: when it
  stays under the target for 2 s, fires and smoke past 30 m are cleared), Fire Limit, Fire Time Limit,
  No Car Fires, No Chain Explosions, Wreck Cleanup (wrecks and bodies 10 to 120 m away, once off screen
  that long), Bullet Impact Size, Traffic and Pedestrian Density, Clear Fire Now.
- **Player**: God Mode, Never Wanted, Unlimited Stamina, No Ragdoll, Police Ignore You, Everyone
  Ignores You, Invisible, Heal, Clear Wanted Level.
- **Vehicle**: Indestructible, Auto Repair, Keep Clean, Repair Now, Boost, Stop Dead.
- **Screen**: leave out screen effects (depth of field, heat haze, lens overlay and more), and Rain Beads
  (game / upright / off).
- **World**: Game Speed (slow motion), Freeze Clock, Set 07:00 / 12:00 / 19:00 / 00:00, No Random
  Police, Clear Area.

`play.log` has `swizz` lines for what the menu does. `LARP_SWIZZ_MENU=0` leaves the game alone.
Use either these fire settings or Kerosene's, not both at once.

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

**Graphics** (F10 > System > Load profile > Swizz loads all of this)
- Resolution 5120x2160 or 3440x1440, frame rate 60, upscaler DLSS (model M) at Quality, upscaler
  sharpening off.
- Frame generation 3x with `skodar`, `dlss_mfg_unlock = on`, Reflex boost.
- Exposure +1.0, vibrance +0.3, warm +0.25, contrast +0.05, gamma 14, motion blur on (limit 4).
- Texture detail full; textures, lighting, volumetrics, particles, reflections, tessellation,
  subsurface scattering, decals, POM, hair, fur, timecycle and every max-texture option at ultra.
- Shadows (directional, local, see-through, grass) high, soft shadows ultra, global illumination,
  mirrors and water high; ray-traced sun shadows medium, ray-traced local, LOD-light and moving
  shadows off; draw distance 1.5.

## Known issues

- Heavy fire and smoke still costs a lot of frame rate (see above).
- Ray-traced local (lamp) shadows leave cars and people without shadows at night; keep them off.
- Grass facing the sun at sunset has a bright white sheen. It is there with every replacement shader
  off and comes from the game's lighting of the grass; it may be the game's own look.
- Alt-tabbing back into the game can freeze it for up to a second as the window gets focus again.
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
  **LovelyCrybaby** (thanos-larp), the larp-dan authors, **sov87** (the weather fix), **skuza-oss**
  (VODKA), **fixafail** (Legend), **SenorFinn** (Golden Hour), **zeldapkmn**, **ZiZc3** (VI-Patch)
  and **iPixzl**.
- **ACDevkit** and the Kerosene contributors for **Kerosene** (MIT), with ViceHook.
- **Ethan Aldrich** for **ViceHook** (MIT): the Larp Swizz menu binds the game's natives and runs its
  tick the way ViceHook does, rewritten in larp; its features follow Kerosene's tested calls.
- **[XCL](https://github.com/ivall/xcl)** by ivall (a reference only; nothing copied).
- Third-party libraries: AMD D3D12 Memory Allocator and FidelityFX CAS, NVIDIA Image Scaling (MIT),
  libdeflate (Eric Biggers, MIT), and NVIDIA DLSS / Streamline and AMD FidelityFX runtimes, which the
  package ships as their vendors allow.
