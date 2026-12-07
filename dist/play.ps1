# Starts the game with larp and the settings we tuned together.
# Usage: right-click > Run with PowerShell, or: powershell -ExecutionPolicy Bypass -File play.ps1
# Edit $GameDir if the game lives somewhere else.
$GameDir = "C:\Users\swizz\Desktop\gta"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$env:LARP_GAME_DIR = $GameDir
# Driver background shader recompiling off (needs Windows Developer Mode; without it larp just warns)
$env:LARP_D3D12_BACKGROUND = "off"
# Streaming decompression: 8 threads below normal priority, so drawing threads win (smoother at speed)
$env:LARP_DSTORAGE_WORKERS = "8"
$env:LARP_DSTORAGE_PRIORITY = "below"
# Mouse & keyboard (delete this line to play with a controller only)
$env:LARP_MNK_BINDINGS = Join-Path $here "larp-bindings.ini"
# Our tuned game settings: installed on first run (an existing settings.ini is left alone;
# delete it, or copy settings.ini over it, to take these again).
$settingsDir = Join-Path $env:LOCALAPPDATA "larp\data\7952987A"
$settingsFile = Join-Path $settingsDir "settings.ini"
if (-not (Test-Path $settingsFile)) {
    New-Item -ItemType Directory -Force $settingsDir | Out-Null
    Copy-Item (Join-Path $here "settings.ini") $settingsFile
    Write-Host "Installed settings.ini to $settingsFile"
}
Set-Location $here
& (Join-Path $here "larp.exe") run (Join-Path $GameDir "game_scarlett_master.exe") --execute 2>&1 | Tee-Object -FilePath (Join-Path $here "play.log")
