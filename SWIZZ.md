# larp-swizz: CNF fork

CNF's larp source of 2026-12-07 with swizz's changes. The `main` branch holds the earlier
fork of upstream larp; this branch is the CNF-based one.

Changes:
- Render scale 0.9 / 0.85 / 0.8 / 0.75 between DLAA and Quality (F10 menu, launcher);
  the launcher picks 0.8 on 20 GB+ cards (crates/larp-game/src/settings.rs, launcher/).
- Loop-invariant hoisting in the shader translator's clean-up, on by default
  (crates/larp-shader/src/emit/bitcode/opt.rs, HOIST; LARP_SHADER_OPT without 128 turns it off).
  Validated against all 19,054 shaders of the title: same validator results as without it.
- Ports: descriptor slot race (#1735), stale heap caches (#1836), and from upstream v1.2.4
  #2322 (atom-table first-frame hang), #2161 (stale .tmp cache files), #1984 (DirectStorage
  command capacity), #1730 (UTF-16/ANSI settings.ini); LARP_D3D12_BACKGROUND, LARP_CAPTURE_FULL.
- Button prompts `Prompts = both`: each Xbox button keeps the title's picture and gets the bound key in a
  small cap above it (crates/larp-hle/src/prompts/both.rs; launcher Controls page).
- crates/larp-shader/examples/dump.rs: translates container files to DXIL for dxc -dumpbin.

The built package is in the release v2.0-cnf.
