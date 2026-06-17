# New-PlaybookArchive.ps1 — spec-compliant snapshot of .source_playbook
#
# Why this exists: PowerShell 5.1's Compress-Archive writes zip entry names with
# backslashes ('\'), violating the zip APPNOTE (which mandates '/'). Windows
# Explorer tolerates that; most other tools (7-Zip views, macOS, Java, web
# viewers) render a flat or empty-looking listing — folders appear "missing".
# This script builds entries with forward slashes via the ZipArchive API and
# includes empty directories (Rules/, Skills/) as proper dir entries.
#
# Usage (from repo root):  powershell -File archives\New-PlaybookArchive.ps1

$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$src = Join-Path $repo '.source_playbook'
if (-not (Test-Path $src)) { throw ".source_playbook not found at $src" }

$stamp = Get-Date -Format 'yyyy-MM-dd_HHmm'
$dest = Join-Path $PSScriptRoot "source_playbook_$stamp.zip"
if (Test-Path $dest) { throw "Refusing to overwrite existing archive: $dest" }

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$fs = [System.IO.File]::Open($dest, [System.IO.FileMode]::CreateNew)
$zip = New-Object System.IO.Compression.ZipArchive($fs, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    $rootLen = (Split-Path $src -Parent).Length + 1

    # files — forward-slash entry names, rooted at .source_playbook/
    Get-ChildItem $src -Recurse -File | ForEach-Object {
        $rel = $_.FullName.Substring($rootLen).Replace('\', '/')
        [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $zip, $_.FullName, $rel, [System.IO.Compression.CompressionLevel]::Optimal)
    }

    # empty directories — preserved as explicit dir entries (trailing '/')
    Get-ChildItem $src -Recurse -Directory | Where-Object {
        @(Get-ChildItem $_.FullName -Force).Count -eq 0
    } | ForEach-Object {
        $rel = $_.FullName.Substring($rootLen).Replace('\', '/') + '/'
        [void]$zip.CreateEntry($rel)
    }
} finally {
    $zip.Dispose()
    $fs.Dispose()
}

# ── verification report ──────────────────────────────────────────────────────
$check = [System.IO.Compression.ZipFile]::OpenRead($dest)
try {
    $files = $check.Entries | Where-Object { $_.Name }
    Write-Host "ARCHIVE: $dest"
    $files | Group-Object { ($_.FullName -split '/')[1] } |
        Sort-Object Name | ForEach-Object { Write-Host ("  {0,-24} {1,3} files" -f $_.Name, $_.Count) }
    Write-Host ("  {0,-24} {1,3} total file entries" -f '', $files.Count)
    $badSep = $files | Where-Object { $_.FullName -match '\\' }
    if ($badSep) { throw "FAIL: $($badSep.Count) entries contain backslashes" }
    Write-Host "  separators: all '/' (spec-compliant)"
} finally {
    $check.Dispose()
}
$hash = (Get-FileHash $dest -Algorithm SHA256).Hash
Write-Host "  sha256: $hash"
Write-Host "Register this snapshot in archives\MANIFEST.md."
