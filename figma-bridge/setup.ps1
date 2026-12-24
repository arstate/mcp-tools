$ErrorActionPreference = "Stop"

$RepoDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$InstallDir = Join-Path $HOME ".local\bin"
$BinName = "figma-bridge-mcp.exe"
$BinPath = Join-Path $InstallDir $BinName

Write-Host "=== Figma Bridge MCP (Pure Rust) Setup ==="

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
  throw "cargo not found. Install Rust from https://rustup.rs first."
}
Write-Host "[OK] cargo: $(cargo --version)"

Write-Host "[1/4] Building figma-bridge-mcp (release)..."
Push-Location $RepoDir
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { cargo build --release }
Pop-Location

Write-Host "[2/4] Installing to $BinPath..."
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item (Join-Path $RepoDir "target\release\$BinName") $BinPath -Force

Write-Host "[3/4] Checking Figma Desktop plugin dist/..."
$CodeJs = Join-Path $RepoDir "plugin\dist\code.js"
$UiHtml = Join-Path $RepoDir "plugin\dist\ui.html"
if (-not (Test-Path $CodeJs) -or -not (Test-Path $UiHtml)) {
  if (Get-Command bun -ErrorAction SilentlyContinue) {
    Push-Location (Join-Path $RepoDir "plugin")
    if (-not (Test-Path "node_modules")) { bun install }
    bun run build
    Pop-Location
  } else {
    Write-Warning "plugin\dist\ missing and bun not installed. Run 'bun install && bun run build' inside plugin\."
  }
} else {
  Write-Host "[OK] Pre-built plugin\dist\ ready."
}

Write-Host "[4/4] Running self-check and smoke test..."
& $BinPath --self-check
& $BinPath --smoke

$ManifestPath = Join-Path $RepoDir "plugin\manifest.json"
Write-Host ""
Write-Host "=== Ready! ==="
Write-Host "1. Figma Desktop -> Plugins -> Development -> Import plugin from manifest:"
Write-Host "   $ManifestPath"
Write-Host "2. Relay (ws://127.0.0.1:4395) auto-starts on first MCP tool call."
Write-Host "   Manual start: $BinPath --relay"
