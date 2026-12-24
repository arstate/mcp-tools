$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)

Write-Host "=== [1/2] Setting up artcraft-office-mcp ==="
& powershell -ExecutionPolicy Bypass -File (Join-Path $RootDir "artcraft-office-mcp\scripts\setup.ps1")

Write-Host ""
Write-Host "=== [2/2] Setting up artcraft-figcraft-mcp ==="
& powershell -ExecutionPolicy Bypass -File (Join-Path $RootDir "artcraft-figcraft-mcp\scripts\setup.ps1")

Write-Host ""
Write-Host "=== [3/3] Installing shared mcp-router skill ==="
$RouterSrc = Join-Path $RootDir "skills\mcp-router"
$RouterDst = Join-Path $HOME ".agents\skills\mcp-router"
if (Test-Path $RouterSrc) {
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $RouterDst) | Out-Null
  Copy-Item $RouterSrc $RouterDst -Recurse -Force
}

Write-Host ""
Write-Host "ALL MCP TOOLS INSTALLED & REGISTERED!"
