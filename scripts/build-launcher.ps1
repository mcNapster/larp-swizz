# Builds the launcher into target\launcher\larpswizz.exe with the .NET SDK (`dotnet`); the program runs on the
# .NET Framework 4.8 that Windows 10 and 11 have. Larp Swizz's launcher: swizz-launcher\ (larpswizz.csproj).
#   .\scripts\build-launcher.ps1
# The launcher sits in the package's folder, larp.exe in bin\ beside it.
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$out = Join-Path $repo 'target\launcher'
& dotnet build (Join-Path $repo 'swizz-launcher\larpswizz.csproj') -c Release -o $out
if ($LASTEXITCODE -ne 0) { throw 'the launcher did not compile' }
"built $(Join-Path $out 'larpswizz.exe')"
