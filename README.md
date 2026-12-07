# larp-swizz

A personal build of [larp](https://github.com/larpcity/larp) (the Xbox Series compatibility layer), tuned for an NVIDIA PC running game build 1.0.2.1 (`b99f876b`). It adds fixes for crashes, stutter and memory, plus mouse and keyboard driving.

`larp-changes.patch` lists every change compared with the larp source this started from.

## Download and play

Grab **larp-build.zip** from the [Releases](../../releases) page, extract it anywhere and read `README.txt` inside. In short: right-click `play.ps1` and pick **Run with PowerShell**. If your game folder isn't `C:\Users\swizz\Desktop\gta`, edit `$GameDir` first.

It's recommended to turn on Developer Mode in Windows 11 first (**Settings → System → For developers → Developer Mode**). That lets larp switch off the driver's background shader recompiling, which otherwise causes CPU heat and stutter.

## What's changed

### Stutter and performance
- **Pipeline list:** pipelines that were drawn before are kept between runs (`drawn-pipelines.txt`), so they aren't rebuilt mid-game. The fix from upstream #1313 is also included, so a file cut short by an interrupted write is handled cleanly.
- **Background recompiling:** the D3D12 driver's background shader recompiling is off (`LARP_D3D12_BACKGROUND`; needs Developer Mode).
- **Decompression threads:** DirectStorage CPU decompression uses 8 workers at below-normal priority (`LARP_DSTORAGE_WORKERS`, `LARP_DSTORAGE_PRIORITY`). Fast driving is much smoother.
- **Texture reads:** read-backs go through their own high-priority direct queue, so they don't stall the frame.
- **Texture upgrades:** at most 2 a frame (in `settings.ini`), which removed the helicopter spikes.
- **From upstream larp v1.2.3:** faster GPU object cleanup (#1765), and the shader cache converts a shader once when several threads ask for it at the same time (#687).

### Crashes and memory
- **Placed-view leak:** placed views that differed only in padding each got a new descriptor, so memory grew. Fixed, after DropItLikeItsHot.
- **Device-removed fixes from DropItLikeItsHot v1.2.2:**
  - the game's range allocator race (hooked at runtime);
  - indirect draws with garbage counts;
  - queued uploads of freed pieces are cancelled.
- **Async game calls:** a use-after-free when the game cancels async calls (upstream #1742).
- **Descriptor slots:** a race on reused slots (#1735), and stale caches left over after a descriptor heap is freed (#1836).
- **Save migration:** no longer deletes folders it doesn't recognise.

### Mouse and keyboard
- The layout follows GTA V on PC (`larp-bindings.ini`, through `LARP_MNK_BINDINGS`), with 1:1 mouse aim.
- **Keyboard driving** (`KeyboardDriving = 1`) works in the driver's seat:
  - W / S are gas / brake.
  - Shift is nitrous (or the horn without it).
  - The mouse aims and left click fires.
  - What the mouse buttons do at the wheel can be changed with `DriveLeftMouse` / `DriveRightMouse`.

  The game's memory is read to tell where the player sits; this is ported from upstream larp's `vehicle.rs`.

## Build

```
cargo build --release -p larp
```

Put the Agility SDK files (`D3D12\`), `nvngx_dlss.dll` and `streamline\` next to `larp.exe`. The release zip already has them.

## Credits and license

All credit goes to the larp authors, the larpcity/larp contributors and RicerBoy's DropItLikeItsHot, whose fixes are ported here. Licensed under GPL-3.0-or-later, the same as larp (see `LICENSE`). The NVIDIA DLSS and Streamline files in the release are NVIDIA's.
