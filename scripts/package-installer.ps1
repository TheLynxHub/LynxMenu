param(
    [switch]$SkipBuild,
    [string]$OutDir = "dist"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot

try {
    if (-not $SkipBuild) {
        Write-Host "Building release binaries (lynx-menu + lynxmenu_hook)..." -ForegroundColor Cyan
        cargo build --release --workspace
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release --workspace failed"
        }
    }

    $exePath = Join-Path $RepoRoot "target\release\lynx-menu.exe"
    $dllPath = Join-Path $RepoRoot "target\release\lynxmenu_hook.dll"
    if (-not (Test-Path $exePath)) { throw "Missing $exePath" }
    if (-not (Test-Path $dllPath)) { throw "Missing $dllPath" }

    $targetDir = Join-Path $RepoRoot $OutDir
    New-Item -ItemType Directory -Force -Path $targetDir | Out-Null
    $setupPath = Join-Path $targetDir "LynxMenu-Setup.exe"

    # Self-extracting overlay layout:
    # [clean lynx-menu.exe][lynxmenu_hook.dll][u64 LE dll_len][b"LYNXINST"]
    $exeBytes = [System.IO.File]::ReadAllBytes($exePath)
    $dllBytes = [System.IO.File]::ReadAllBytes($dllPath)
    $lenBytes = [System.BitConverter]::GetBytes([uint64]$dllBytes.Length)
    $magicBytes = [System.Text.Encoding]::ASCII.GetBytes("LYNXINST")

    $fs = [System.IO.File]::Create($setupPath)
    try {
        $fs.Write($exeBytes, 0, $exeBytes.Length)
        $fs.Write($dllBytes, 0, $dllBytes.Length)
        $fs.Write($lenBytes, 0, $lenBytes.Length)
        $fs.Write($magicBytes, 0, $magicBytes.Length)
    } finally {
        $fs.Dispose()
    }

    $totalMb = [math]::Round((Get-Item $setupPath).Length / 1MB, 2)
    $sha256 = (Get-FileHash -Path $setupPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $shaPath = "$setupPath.sha256"
    [System.IO.File]::WriteAllText($shaPath, "$sha256  LynxMenu-Setup.exe`n")
    Write-Host "Packaged standalone installer: $setupPath ($totalMb MB)" -ForegroundColor Green
    Write-Host "  Embedded hook DLL: $([math]::Round($dllBytes.Length / 1KB, 1)) KB" -ForegroundColor DarkGray
    Write-Host "  SHA-256 checksum: $shaPath ($sha256)" -ForegroundColor DarkGray
} finally {
    Pop-Location
}
