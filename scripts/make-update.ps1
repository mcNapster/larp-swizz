# Makes a package zip into an update the launcher can install (launcher\Updater.cs), in two passes:
#   1. .\scripts\make-update.ps1 -Zip ..\..\CNF-larp-2026-12-07.zip -Version 2026.12.7.1
#      Puts version.txt into the zip. The zip is final from here: upload it now and copy its share link.
#   2. .\scripts\make-update.ps1 -Zip ..\..\CNF-larp-2026-12-07.zip -Version 2026.12.7.1 -Url '<the zip's link>' `
#          -Notes 'Cursor hides on controller | Shader heap fix'
#      Leaves the zip as it is and writes update.ini beside it (version, link, SHA-256, size, notes), signed with
#      the publisher's private key. Replace update.ini at the link in the package's update-url.txt.
# A Dropbox share link (dl=0) is turned into its download link (dl=1). -Notes: one line; ' | ' starts a new line
# in the launcher's dialog. The private key (default: larp-src\update-key\private.xml, outside this tree) must
# never be shared or committed.
param(
    [Parameter(Mandatory)] [string] $Zip,
    [Parameter(Mandatory)] [string] $Version,
    [string] $Url = '',
    [string] $Notes = '',
    [string] $Key = (Join-Path (Split-Path (Split-Path $PSScriptRoot -Parent) -Parent) 'update-key\private.xml'),
    [string] $Out = ''
)
$ErrorActionPreference = 'Stop'
$v = [Version]$Version
$Zip = (Resolve-Path $Zip).Path
if ($Out -eq '') { $Out = Join-Path (Split-Path $Zip -Parent) 'update.ini' }

# A Dropbox link, as a direct download.
function ConvertTo-Direct([string] $link) {
    if ($link -notmatch '^https://(www\.)?dropbox\.com/') { return $link }
    if ($link -match '[?&]dl=\d') { return $link -replace '([?&])dl=\d', '${1}dl=1' }
    if ($link.Contains('?')) { return "$link&dl=1" }
    return "$link?dl=1"
}

Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
function Get-Name($entry) { $entry.FullName.Replace('\', '/') }

# The zip's top folder (where larpswizz.exe is) and the version its version.txt says ('' without one).
$z = [System.IO.Compression.ZipFile]::OpenRead($Zip)
try {
    $launcher = $z.Entries | Where-Object { (Get-Name $_) -match '^([^/]*/)?larpswizz\.exe$' } | Select-Object -First 1
    if (-not $launcher) { throw 'the zip has no larpswizz.exe at its top (or in its top folder)' }
    $prefix = (Get-Name $launcher) -replace 'larpswizz\.exe$', ''
    if (-not ($z.Entries | Where-Object { (Get-Name $_) -ieq "${prefix}bin/larp.exe" })) { throw 'the zip has no bin\larp.exe' }
    $have = ''
    $entry = $z.Entries | Where-Object { (Get-Name $_) -ieq "${prefix}version.txt" } | Select-Object -First 1
    if ($entry) { $r = New-Object System.IO.StreamReader($entry.Open()); $have = $r.ReadToEnd().Trim(); $r.Dispose() }
} finally { $z.Dispose() }

if ($Url -eq '') {
    # Pass 1: version.txt into the zip (only opened for writing when it changes).
    if ($have -ne "$v") {
        $z = [System.IO.Compression.ZipFile]::Open($Zip, 'Update')
        try {
            $z.Entries | Where-Object { (Get-Name $_) -ieq "${prefix}version.txt" } | ForEach-Object { $_.Delete() }
            $w = New-Object System.IO.StreamWriter(($z.CreateEntry("${prefix}version.txt")).Open())
            $w.Write("$v`r`n"); $w.Dispose()
        } finally { $z.Dispose() }
    }
    "pass 1 done: $Zip is version $v."
    "Upload it now, copy its share link, then run again with -Url '<link>' -Notes '...'"
    return
}

# Pass 2: the zip as uploaded, signed.
if ($have -ne "$v") { throw "the zip's version.txt is '$have', not $v`: run pass 1 (without -Url) first, then upload the zip" }
if (-not (Test-Path $Key)) { throw "no private key at $Key" }
$Url = ConvertTo-Direct $Url
if (-not $Url.StartsWith('https://')) { throw 'the zip link must be https://' }
$hash = (Get-FileHash -Algorithm SHA256 $Zip).Hash.ToLowerInvariant()
$size = (Get-Item $Zip).Length
$lines = @(
    '; Larp Swizz update (scripts\make-update.ps1); the launcher checks the signature below.',
    "version = $v",
    "url = $Url",
    "sha256 = $hash",
    "size = $size",
    "notes = $($Notes -replace '[\r\n]+', ' | ')"
)
$signed = [string]::Join("`n", $lines)
$rsa = New-Object System.Security.Cryptography.RSACryptoServiceProvider (New-Object System.Security.Cryptography.CspParameters 24)
$rsa.PersistKeyInCsp = $false
$rsa.FromXmlString([IO.File]::ReadAllText($Key))
$sig = [Convert]::ToBase64String($rsa.SignData([Text.Encoding]::UTF8.GetBytes($signed), 'SHA256'))
$rsa.Dispose()
[IO.File]::WriteAllText($Out, $signed + "`nsignature = $sig`n", (New-Object Text.UTF8Encoding $false))
"update $v signed: $Out"
"  zip  $Zip ($([math]::Round($size / 1MB)) MB, sha256 $hash)"
"  link $Url"
"Now replace update.ini in Dropbox (same name, same folder) so its link stays the same."
