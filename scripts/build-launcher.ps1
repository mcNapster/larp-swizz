# Builds the launcher into target\launcher\larpswizz.exe with the C# compiler of the .NET Framework that
# Windows 10 and 11 have; nothing to install. Larp Swizz's launcher: swizz-launcher\LarpSwizz.cs.
#   .\scripts\build-launcher.ps1
# The launcher sits in the package's folder, larp.exe in bin\ beside it.
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (-not (Test-Path $csc)) { throw "No $csc (the .NET Framework 4 compiler)." }
$out = Join-Path $repo 'target\launcher'
New-Item -ItemType Directory -Force $out | Out-Null
$exe = Join-Path $out 'larpswizz.exe'
$src = Join-Path $repo 'swizz-launcher'
& $csc -nologo -target:winexe -platform:anycpu -optimize+ "-out:$exe" "-win32icon:$(Join-Path $src 'swizz.ico')" -r:System.dll -r:System.Core.dll -r:System.Drawing.dll -r:System.Windows.Forms.dll -r:System.IO.Compression.dll -r:System.IO.Compression.FileSystem.dll (Join-Path $src 'LarpSwizz.cs')
if ($LASTEXITCODE -ne 0) { throw 'the launcher did not compile' }
"built $exe"
