@echo off
rem Starts the game with larp and our tuned options (no PowerShell script needed).
rem The game folder is asked for the first time and remembered in game-dir.txt.
setlocal EnableExtensions
set "HERE=%~dp0"
set "EXE=game_scarlett_master.exe"
set "SAVED=%HERE%game-dir.txt"
set "GAME_DIR="

rem 1. The folder chosen last time.
if exist "%SAVED%" set /p GAME_DIR=<"%SAVED%"
if defined GAME_DIR if exist "%GAME_DIR%\%EXE%" goto found

rem 2. A few usual places.
for %%D in ("%USERPROFILE%\Desktop\gta" "%USERPROFILE%\Desktop\GTA VI" "%USERPROFILE%\Downloads\gta" "C:\gta" "D:\gta" "C:\Games\gta" "D:\Games\gta") do (
  if exist "%%~D\%EXE%" (
    set "GAME_DIR=%%~D"
    goto save
  )
)

rem 3. Ask: a folder picker (a one-line PowerShell command, no script).
echo Pick the game folder (the one with %EXE% in it)...
for /f "usebackq delims=" %%P in (`powershell -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description = 'Select the GTA folder (it has %EXE% in it)'; $d.ShowNewFolderButton = $false; if ($d.ShowDialog() -eq 'OK') { $d.SelectedPath }" 2^>nul`) do set "GAME_DIR=%%P"
if defined GAME_DIR if exist "%GAME_DIR%\%EXE%" goto save

rem 4. Or typed / pasted.
:ask
echo.
if defined GAME_DIR echo "%GAME_DIR%" has no %EXE% in it.
echo Paste the full path of the game folder (the one with %EXE% in it) and press Enter.
echo Tip: in Explorer, open the folder, click the address bar, Ctrl+C.
set "GAME_DIR="
set /p GAME_DIR=Game folder: 
if not defined GAME_DIR goto ask
set "GAME_DIR=%GAME_DIR:"=%"
if "%GAME_DIR:~-1%"=="\" set "GAME_DIR=%GAME_DIR:~0,-1%"
if not exist "%GAME_DIR%\%EXE%" goto ask

:save
> "%SAVED%" echo %GAME_DIR%
echo Game folder: %GAME_DIR% (saved in game-dir.txt; delete that file to choose again)

:found
set "LARP_GAME_DIR=%GAME_DIR%"
rem Driver background shader recompiling off (needs Windows Developer Mode; without it larp just warns)
set "LARP_D3D12_BACKGROUND=off"
rem Streaming decompression: 8 threads below normal priority, so drawing threads win
set "LARP_DSTORAGE_WORKERS=8"
set "LARP_DSTORAGE_PRIORITY=below"
rem Mouse and keyboard (delete this line to play with a controller only)
set "LARP_MNK_BINDINGS=%HERE%larp-bindings.ini"
rem Ultrawide 21:9 monitor? Remove "rem " from the next line (3440x1440, 2560x1080 or 5120x1440).
rem set "LARP_RESOLUTION=3440x1440"

rem Our tuned game settings, installed on first run (an existing settings.ini is left alone)
set "SETTINGS_DIR=%LOCALAPPDATA%\larp\data\7952987A"
if not exist "%SETTINGS_DIR%\settings.ini" (
  if not exist "%SETTINGS_DIR%" mkdir "%SETTINGS_DIR%"
  copy /y "%HERE%settings.ini" "%SETTINGS_DIR%\settings.ini" >nul
  echo Installed settings.ini to %SETTINGS_DIR%
)

cd /d "%HERE%"
echo Starting larp... (a log goes to play.log)
"%HERE%larp.exe" run "%GAME_DIR%\%EXE%" --execute > "%HERE%play.log" 2>&1
set "RESULT=%ERRORLEVEL%"
if not "%RESULT%"=="0" (
  echo larp exited with code %RESULT%. See play.log next to play.cmd.
  pause
)
exit /b %RESULT%
