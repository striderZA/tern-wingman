# Install Tern Wingman on Windows from a published release.
#
# Downloads the release zip and SHA256SUMS, verifies the checksum, unpacks
# the archive, and runs its `tern-wingman.exe install`: that keeps the program
# and plugin in ~/.tern-wingman, links the plugin in Tern, and writes the
# how-to skill for omp.
#
# Runs on Windows PowerShell 5.1 or later.

param(
    [string]$Version = "",
    [string]$Window = "",
    [switch]$NoLink,
    [switch]$DryRun,
    [switch]$Help
)

$ErrorActionPreference = "Stop"

$Repo = "striderZA/tern-wingman"
$DownloadRoot = "https://github.com/$Repo/releases"
$AssetPrefix = "tern-wingman-"
$AssetSuffix = "-windows-x64.zip"

function Usage {
@'
Usage: install.ps1 [options]

Installs the newest Tern Wingman release for Windows. The script downloads the
release archive and SHA256SUMS, verifies the checksum, and runs the archive's
`tern-wingman.exe install` (which keeps the program and plugin in
~/.tern-wingman, links the plugin in Tern, and writes the omp skill).

Options:
  -Version X.Y.Z   Install a specific release instead of the newest one.
  -Window KEY      Link the plugin in the Tern window whose daemon is KEY.
  -NoLink          Write the files but do not link the plugin in Tern.
  -DryRun          Download, verify and unpack, then print what would run.
  -Help            Show this help.
'@
}

function Die([string]$Message) {
    Write-Error "install.ps1: $Message"
    exit 1
}

if ($Help) {
    Usage
    exit 0
}

if ($Version) {
    if ($Version -notmatch '^[vV]?[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.+-]+)?$') {
        Die "'$Version' is not a release version like 1.2.3."
    }
    $Version = $Version -replace '^[vV]', ''
}

# Windows PowerShell 5.1 defaults to TLS 1.0/1.1 for some configurations;
# GitHub requires TLS 1.2. Force it before any download.
if (-not ([Net.ServicePointManager]::SecurityProtocol -band [Net.SecurityProtocolType]::Tls12)) {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
}

function Download([string]$Url, [string]$Destination) {
    Write-Host "Downloading $Url ..."
    try {
        Invoke-WebRequest -Uri $Url -OutFile $Destination -UseBasicParsing
    }
    catch {
        Die "Could not download $Url. $($_.Exception.Message)"
    }
}

$Work = Join-Path $env:TEMP ("tern-wingman-install-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $Work -Force | Out-Null
try {
    if ($Version) {
        $Base = "$DownloadRoot/download/v$Version"
        $Asset = "${AssetPrefix}${Version}${AssetSuffix}"
    }
    else {
        # Always resolves to the newest published release.
        $Base = "$DownloadRoot/latest/download"
        $Asset = ""
    }
    $Sums = Join-Path $Work "SHA256SUMS"
    Download "$Base/SHA256SUMS" $Sums

    # With no version, SHA256SUMS names the newest release's archive for this platform.
    if (-not $Version) {
        $pattern = '^' + [regex]::Escape($AssetPrefix) + '(.+)' + [regex]::Escape($AssetSuffix) + '$'
        foreach ($line in Get-Content -LiteralPath $Sums) {
            if ($line -match '^([0-9a-fA-F]{64})\s+\*?(.+)$') {
                $name = $Matches[2].Trim()
                if ($name -match $pattern) {
                    $Asset = $name
                    $Version = $Matches[1]
                    break
                }
            }
        }
        if (-not $Asset) {
            Die "SHA256SUMS has no ${AssetPrefix}<version>${AssetSuffix} entry."
        }
    }

    $Archive = Join-Path $Work $Asset
    Download "$Base/$Asset" $Archive

    $expected = $null
    foreach ($line in Get-Content -LiteralPath $Sums) {
        # <64 hex>  <name>
        if ($line -match '^([0-9a-fA-F]{64})\s+\*?(.+)$') {
            $name = $Matches[2].Trim()
            if ($name -eq $Asset) {
                $expected = $Matches[1]
                break
            }
        }
    }
    if (-not $expected) {
        Die "SHA256SUMS has no entry for $Asset."
    }

    # Hashed through the .NET API rather than Get-FileHash: the cmdlet lives in
    # Microsoft.PowerShell.Utility, which some machines' PSModulePath shadows with
    # the PowerShell 7 copy that PowerShell 5.1 cannot load. Streamed, like
    # Get-FileHash, so a large archive is not held in memory whole.
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $stream = [System.IO.File]::OpenRead($Archive)
        try {
            $actual = ([System.BitConverter]::ToString($sha.ComputeHash($stream))).Replace("-", "").ToLowerInvariant()
        }
        finally {
            $stream.Dispose()
        }
    }
    finally {
        $sha.Dispose()
    }
    if ($actual -ne $expected.ToLowerInvariant()) {
        Die "Checksum mismatch for ${Asset}: the download is corrupt. Nothing was changed."
    }
    Write-Host "Checksum verified."

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    try {
        $zip = [System.IO.Compression.ZipFile]::OpenRead($Archive)
    }
    catch {
        Die "The download is not a valid .zip archive. $($_.Exception.Message)"
    }
    try {
        $names = @($zip.Entries | ForEach-Object { $_.FullName -replace '\\', '/' })
        foreach ($name in $names) {
            if ($name -match '^/' -or $name -match '(^|/)\.\.(/|$)') {
                Die "The archive contains an unsafe path."
            }
        }
        if (-not ($names | Where-Object { $_ -eq "tern-wingman.exe" -or $_ -eq "./tern-wingman.exe" })) {
            Die "The archive is missing tern-wingman.exe."
        }
    }
    finally {
        $zip.Dispose()
    }

    $Extract = Join-Path $Work "extract"
    New-Item -ItemType Directory -Path $Extract -Force | Out-Null
    try {
        [System.IO.Compression.ZipFile]::ExtractToDirectory($Archive, $Extract)
    }
    catch {
        Die "Could not extract the archive. $($_.Exception.Message)"
    }
    $Exe = Join-Path $Extract "tern-wingman.exe"
    if (-not (Test-Path -LiteralPath $Exe -PathType Leaf)) {
        $found = Get-ChildItem -LiteralPath $Extract -Filter "tern-wingman.exe" -Recurse -File |
            Select-Object -First 1
        if ($found) { $Exe = $found.FullName }
        else { Die "The archive does not contain tern-wingman.exe." }
    }

    $installArgs = @("install")
    if ($Window) { $installArgs += @("--window", $Window) }
    if ($NoLink) { $installArgs += "--no-link" }

    if ($DryRun) {
        $what = if ($Version) { "v$Version" } else { "the newest release" }
        Write-Host "Dry run: verified $what ($Asset), would run: tern-wingman.exe $($installArgs -join ' ')"
        exit 0
    }

    Write-Host "Running: tern-wingman.exe $($installArgs -join ' ')"
    & $Exe @installArgs
    if ($LASTEXITCODE -ne 0) {
        Die "tern-wingman install failed (exit $LASTEXITCODE)."
    }
}
finally {
    Remove-Item -LiteralPath $Work -Recurse -Force -ErrorAction SilentlyContinue
}
