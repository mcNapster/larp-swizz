LARP BUILD (with our fixes and settings)
========================================

WHAT'S IN HERE
  larp.exe            the compatibility layer (with all our crash / stutter fixes)
  play.cmd            starts the game with our tuned options (double-click it)
  play.ps1            the same, as a PowerShell script
  settings.ini        our game settings (40 fps, DLSS Quality + 2x frame gen,
                      motion blur off, medium local shadows, 2 texture upgrades a frame)
  larp-bindings.ini   mouse & keyboard keys (GTA V style, keyboard driving on)
  shader-replace\     larp's fixed shaders (required)
  D3D12\, streamline\, nvngx_dlss.dll   DirectX 12 Agility + NVIDIA DLSS files:
                      keep them next to larp.exe

HOW TO PLAY
  1. Extract this zip anywhere (keep all files together).
  2. Double-click play.cmd. The first time, if it can't find the game, it
     asks for the game folder (the one with game_scarlett_master.exe in it)
     and remembers it in game-dir.txt. Delete game-dir.txt to choose again.
  3. Ultrawide monitor: in play.cmd remove "rem " before the
     LARP_RESOLUTION line (3440x1440, 2560x1080 or 5120x1440).
     (play.ps1 is the PowerShell version: right-click > "Run with PowerShell";
      edit its $GameDir line.)
  4. Left-click in the game window to capture the mouse; F10 releases it
     (F10 is also larp's settings menu, F9 the performance overlay).

  The first run copies settings.ini to
    %LOCALAPPDATA%\larp\data\7952987A\settings.ini
  It won't overwrite one that's already there. To reset to these settings,
  delete that file and run play.cmd again.

  A play.log is written next to play.cmd each run (useful if something breaks).

TURN ON DEVELOPER MODE (WINDOWS 11) - RECOMMENDED
  larp switches off the NVIDIA driver's background shader recompiling, which
  stops CPU heat and stutter while you play. Windows only allows that with
  Developer Mode on. Without it, the game still runs; larp just logs a warning.

  1. Press Win + I to open Settings.
  2. Go to System > For developers.
     (Older Windows 11 versions: Privacy & security > For developers.)
  3. Turn on "Developer Mode".
  4. Click "Yes" when Windows asks to confirm.
  5. Restart the game (a PC restart isn't needed).

  Windows 10: Settings > Update & Security > For developers > Developer mode.

MOUSE & KEYBOARD (larp-bindings.ini)
  On foot:  WASD move, mouse look, LMB shoot, RMB aim, Shift sprint,
            Space jump, Ctrl crouch, R reload, F/E enter / interact,
            Q cover, Tab weapon wheel, B or middle mouse melee,
            C look behind, T phone, V/M map, Esc/P pause.
  Driving:  W gas, S brake/reverse, A/D steer, Space handbrake,
            Shift nitrous (horn without it), mouse aims, LMB fires,
            Tab weapon menu.
  Edit larp-bindings.ini and restart the game to change keys. To play with
  a controller only, delete the LARP_MNK_BINDINGS line in play.cmd (or play.ps1).
