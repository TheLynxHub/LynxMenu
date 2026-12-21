param(
    [switch]$SkipBuild,
    [string]$OutDir = "dist"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot

try {
    if (-not $SkipBuild) {
        Write-Host "Building release binaries (lynx-menu + lynxmenu_hook + setup launcher)..." -ForegroundColor Cyan
        cargo build --release --workspace
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release --workspace failed"
        }
    }

    $exePath = Join-Path $RepoRoot "target\release\lynx-menu.exe"
    $dllPath = Join-Path $RepoRoot "target\release\lynxmenu_hook.dll"
    $stubPath = Join-Path $RepoRoot "target\release\lynxmenu-setup-stub.exe"
    $packerPath = Join-Path $RepoRoot "target\release\lynxmenu-setup-pack.exe"
    if (-not (Test-Path $exePath)) { throw "Missing $exePath" }
    if (-not (Test-Path $dllPath)) { throw "Missing $dllPath" }
    if (-not (Test-Path $stubPath)) { throw "Missing $stubPath" }
    if (-not (Test-Path $packerPath)) { throw "Missing $packerPath" }

    $cargoToml = Get-Content -Path (Join-Path $RepoRoot "Cargo.toml") -Raw
    if ($cargoToml -notmatch '(?ms)^\[package\].*?^version\s*=\s*"([^"]+)"') {
        throw "Could not find [package] version in Cargo.toml"
    }
    $version = $Matches[1].Trim()
    if ($version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') {
        throw "Invalid semver version in Cargo.toml: $version"
    }

    $setupName = "LynxMenu-$version-Setup.exe"
    $portableName = "LynxMenu-$version-Portable.zip"

    $targetDir = Join-Path $RepoRoot $OutDir
    New-Item -ItemType Directory -Force -Path $targetDir | Out-Null
    $setupPath = Join-Path $targetDir $setupName

    # Compressed self-extracting overlay layout:
    # [lynxmenu-setup-stub.exe][XZ(BCJ x86 + LZMA2): exe + dll][u64 LE xz_len][b"LYNXSFX1"]
    & $packerPath $stubPath $exePath $dllPath $setupPath
    if ($LASTEXITCODE -ne 0) {
        throw "lynxmenu-setup-pack failed"
    }

    $totalMb = [math]::Round((Get-Item $setupPath).Length / 1MB, 2)
    $exeMb = [math]::Round((Get-Item $exePath).Length / 1MB, 2)
    $dllKb = [math]::Round((Get-Item $dllPath).Length / 1KB, 1)
    $stubKb = [math]::Round((Get-Item $stubPath).Length / 1KB, 1)
    $sha256 = (Get-FileHash -Path $setupPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $shaPath = "$setupPath.sha256"
    [System.IO.File]::WriteAllText($shaPath, "$sha256  $setupName`n")
    Write-Host "Packaged compressed standalone installer: $setupPath ($totalMb MB)" -ForegroundColor Green
    Write-Host "  Launcher stub: $stubKb KB | App: $exeMb MB | Hook DLL: $dllKb KB" -ForegroundColor DarkGray
    Write-Host "  SHA-256 checksum: $shaPath ($sha256)" -ForegroundColor DarkGray

    # Portable archive ships just `lynx-menu.exe` and `lynxmenu_hook.dll`; release builds outside
    # the registered install folder auto-detect portable mode without any marker file or blank config.
    $portableStage = Join-Path $targetDir "_portable_staging"
    $portableZip = Join-Path $targetDir $portableName
    if (Test-Path $portableStage) { Remove-Item -Recurse -Force $portableStage }
    New-Item -ItemType Directory -Force -Path $portableStage | Out-Null
    try {
        Copy-Item $exePath -Destination (Join-Path $portableStage "lynx-menu.exe")
        Copy-Item $dllPath -Destination (Join-Path $portableStage "lynxmenu_hook.dll")
        if (Test-Path $portableZip) { Remove-Item -Force $portableZip }
        Compress-Archive -Path (Join-Path $portableStage "*") -DestinationPath $portableZip -Force
    } finally {
        if (Test-Path $portableStage) { Remove-Item -Recurse -Force $portableStage }
    }
    $portableMb = [math]::Round((Get-Item $portableZip).Length / 1MB, 2)
    $portableSha = (Get-FileHash -Path $portableZip -Algorithm SHA256).Hash.ToLowerInvariant()
    $portableShaPath = "$portableZip.sha256"
    [System.IO.File]::WriteAllText($portableShaPath, "$portableSha  $portableName`n")
    Write-Host "Packaged portable archive: $portableZip ($portableMb MB)" -ForegroundColor Green
    Write-Host "  SHA-256 checksum: $portableShaPath ($portableSha)" -ForegroundColor DarkGray
} finally {
    Pop-Location
}
