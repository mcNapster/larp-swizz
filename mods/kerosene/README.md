# Kerosene changes (fire settings)

The release package ships Kerosene (https://github.com/ACDevkit/Kerosene, MIT, by ACDevkit and the Kerosene
contributors) built from source with the changes in `kerosene-swizz.patch`, made against its 0.10.0-alpha
commit `ceb9154`:

- World > Fire Limit, Fire Time Limit and No Car Fires (`src/world.cpp`): see the main README, "Fire, smoke
  and frame rate".
- Benchmark helpers for the lab file (`src/lab.cpp`: `clock`, `wkeep`, `heading`; `src/weather.cpp`: `keepLab`).
- The clean-recording key moved from F8 to F3 (`src/ui.cpp`), since F8 is taken on the author's PC.

Apply with `git apply kerosene-swizz.patch` in a Kerosene checkout at `ceb9154`, then build with its `build.bat`.
