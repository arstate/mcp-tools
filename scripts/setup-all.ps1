param(
  [ValidateSet("all", "office", "figcraft")]
  [string]$Only = "all"
)

$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)

if ($Only -eq "all" -or $Only -eq "office") {
  Write-Host "=== Setting up artcraft-office-mcp (office) ==="
  & powershell -ExecutionPolicy Bypass -File (Join-Path $RootDir "artcraft-office-mcp\scripts\setup.ps1")
  Write-Host ""
}

if ($Only -eq "all" -or $Only -eq "figcraft") {
  Write-Host "=== Setting up artcraft-figcraft-mcp (figcraft) ==="
  & powershell -ExecutionPolicy Bypass -File (Join-Path $RootDir "artcraft-figcraft-mcp\scripts\setup.ps1")
  Write-Host ""
}

Write-Host "=== Installing shared mcp-router skill ==="
$RouterSrc = Join-Path $RootDir "skills\mcp-router"
$RouterDst = Join-Path $HOME ".agents\skills\mcp-router"
if (Test-Path $RouterSrc) {
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $RouterDst) | Out-Null
  Copy-Item $RouterSrc $RouterDst -Recurse -Force
}

Write-Host ""
Write-Host "SETUP COMPLETE ($Only)!"
