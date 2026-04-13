[CmdletBinding()]
param(
    [switch]$Release = $true,
    [switch]$SkipNpmInstall
)

$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)

function Require-Command {
    param([string]$Name)
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if (-not $cmd) {
        throw "Missing command: $Name"
    }
    return $cmd.Source
}

$projectRoot = [IO.Path]::GetFullPath($PSScriptRoot)
$srcTauriDir = Join-Path $projectRoot "src-tauri"
$outputRoot = Join-Path $srcTauriDir "target\release\bundle"

Write-Host "== LongStudio desktop build =="
Write-Host "Project root: $projectRoot"

$null = Require-Command -Name "cargo.exe"
$null = Require-Command -Name "npm.cmd"

if (-not $SkipNpmInstall -or -not (Test-Path -LiteralPath (Join-Path $projectRoot "node_modules"))) {
    Write-Host ""
    Write-Host "[1/3] Installing npm dependencies..."
    & npm.cmd install
    if ($LASTEXITCODE -ne 0) {
        throw "npm install failed with exit code $LASTEXITCODE"
    }
}

Write-Host ""
Write-Host "[2/3] Building frontend..."
& npm.cmd run build
if ($LASTEXITCODE -ne 0) {
    throw "npm run build failed with exit code $LASTEXITCODE"
}

Write-Host ""
Write-Host "[3/3] Building Windows desktop EXE..."
& npm.cmd run tauri:build
if ($LASTEXITCODE -ne 0) {
    throw "tauri build failed with exit code $LASTEXITCODE"
}

Write-Host ""
Write-Host "Build finished."
Write-Host "Artifacts directory: $outputRoot"
