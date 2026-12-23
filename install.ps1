<#
.SYNOPSIS
  Install gem2obs from GitHub Releases on Windows.

.EXAMPLE
  irm https://raw.githubusercontent.com/TheMagicianDev/gem2obs/main/install.ps1 | iex

.EXAMPLE
  & .\install.ps1 -Version v0.1.0 -InstallDir "$env:LOCALAPPDATA\gem2obs\bin"
#>
param(
    [string]$Version = $env:GEM2OBS_VERSION,
    [string]$InstallDir = $(if ($env:GEM2OBS_INSTALL_DIR) { $env:GEM2OBS_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "gem2obs\bin" }),
    [string]$Repo = $(if ($env:GEM2OBS_REPO) { $env:GEM2OBS_REPO } else { "TheMagicianDev/gem2obs" })
)

$ErrorActionPreference = "Stop"
$BinName = "gem2obs"

if ($PSVersionTable.PSVersion.Major -lt 6) {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
}

function Get-WindowsTarget {
    $arch = $null
    try {
        $arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
    } catch {
        $arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    }

    switch -Regex ($arch) {
        "^(X64|AMD64)$" { return "x86_64-pc-windows-msvc" }
        "^Arm64$|^ARM64$" { return "aarch64-pc-windows-msvc" }
        default { throw "Unsupported Windows architecture: $arch" }
    }
}

$target = Get-WindowsTarget

if ([string]::IsNullOrWhiteSpace($Version)) {
    Write-Host "Fetching latest release tag for $Repo..."
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ "User-Agent" = "gem2obs-installer" }
    $Version = $release.tag_name
    if ([string]::IsNullOrWhiteSpace($Version)) {
        throw "Could not determine latest release tag from GitHub (pass -Version vX.Y.Z)."
    }
}

$archive = "$BinName-$Version-$target.zip"
$baseUrl = "https://github.com/$Repo/releases/download/$Version"
$tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("gem2obs-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null

try {
    $archivePath = Join-Path $tmpDir $archive
    $sumsPath = Join-Path $tmpDir "SHA256SUMS.txt"

    Write-Host "Downloading $archive..."
    Invoke-WebRequest -Uri "$baseUrl/$archive" -OutFile $archivePath -UseBasicParsing
    Invoke-WebRequest -Uri "$baseUrl/SHA256SUMS.txt" -OutFile $sumsPath -UseBasicParsing

    $expected = $null
    foreach ($line in Get-Content $sumsPath) {
        $parts = $line.Trim() -split "\s+", 2
        if ($parts.Length -eq 2) {
            $fileName = $parts[1].TrimStart("*")
            if ($fileName -eq $archive) {
                $expected = $parts[0].ToLowerInvariant()
                break
            }
        }
    }
    if (-not $expected) {
        throw "Checksum entry for $archive not found in SHA256SUMS.txt"
    }

    $actual = (Get-FileHash -Path $archivePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $expected) {
        throw "Checksum mismatch for $archive (expected $expected, got $actual)"
    }
    Write-Host "Checksum verified."

    $extractDir = Join-Path $tmpDir "extract"
    Expand-Archive -Path $archivePath -DestinationPath $extractDir -Force

    $extractedExe = Join-Path $extractDir "$BinName-$Version-$target\$BinName.exe"
    if (-not (Test-Path $extractedExe)) {
        throw "Binary not found in archive: $extractedExe"
    }

    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    $destExe = Join-Path $InstallDir "$BinName.exe"
    Copy-Item -Path $extractedExe -Destination $destExe -Force

    Write-Host "Installed $BinName $Version to $destExe"

    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $normalizedInstall = $InstallDir.TrimEnd("\")
    $pathEntries = @()
    if ($userPath) {
        $pathEntries = $userPath -split ";" | Where-Object { $_ } | ForEach-Object { $_.TrimEnd("\") }
    }

    if ($pathEntries -notcontains $normalizedInstall) {
        $newUserPath = if ($userPath) { "$($userPath.TrimEnd(';'));$InstallDir" } else { $InstallDir }
        [Environment]::SetEnvironmentVariable("Path", $newUserPath, "User")
        $env:Path = "$env:Path;$InstallDir"
        Write-Host ""
        Write-Host "Added $InstallDir to your user PATH. Restart your terminal if needed."
    }
} finally {
    Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue
}
