param(
  [ValidateSet("all", "office", "figcraft", "figma-bridge")]
  [string]$Only = "all"
)

$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)

if ($Only -eq "all" -or $Only -eq "office") {
  Write-Host "=== Setting up office-mcp (office) ==="
  & powershell -ExecutionPolicy Bypass -File (Join-Path $RootDir "office-mcp\scripts\setup.ps1")
  Write-Host ""
}

if ($Only -eq "all" -or $Only -eq "figcraft") {
  Write-Host "=== Setting up figcraft (figcraft) ==="
  & powershell -ExecutionPolicy Bypass -File (Join-Path $RootDir "figcraft\scripts\setup.ps1")
  Write-Host ""
}

if ($Only -eq "all" -or $Only -eq "figma-bridge") {
  Write-Host "=== Setting up figma-bridge (figma-bridge) ==="
  if (-not (Get-Command bun -ErrorAction SilentlyContinue)) {
    throw "Bun runtime not found. Install from https://bun.sh first."
  }
  $FbDir = Join-Path $RootDir "figma-bridge"
  Push-Location (Join-Path $FbDir "server")
  if (-not (Test-Path "node_modules")) { bun install }
  Pop-Location
  Push-Location (Join-Path $FbDir "plugin")
  if (-not (Test-Path "dist\code.js") -or -not (Test-Path "dist\ui.html")) {
    if (-not (Test-Path "node_modules")) { bun install }
    bun run build
  }
  Pop-Location
  $OcCfg = Join-Path $HOME ".config\opencode\opencode.json"
  if (Test-Path $OcCfg) {
    Copy-Item $OcCfg "$OcCfg.bak.$(Get-Date -Format 'yyyyMMddHHmmss')"
    $Json = Get-Content $OcCfg -Raw | ConvertFrom-Json
    if (-not $Json.mcp) { $Json | Add-Member -NotePropertyName "mcp" -NotePropertyValue ([pscustomobject]@{}) }
    if (-not $Json.mcp.servers) { $Json.mcp | Add-Member -NotePropertyName "servers" -NotePropertyValue ([pscustomobject]@{}) }
    $ServerPath = Join-Path $FbDir "server\index.ts"
    $Entry = [pscustomobject]@{ type = "local"; command = @((Get-Command bun).Source, $ServerPath); disabled = $false }
    $Json.mcp.servers | Add-Member -NotePropertyName "figma-bridge" -NotePropertyValue $Entry -Force
    $JsonOut = $Json | ConvertTo-Json -Depth 20
    [System.IO.File]::WriteAllText($OcCfg, $JsonOut, [System.Text.UTF8Encoding]::new($false))
  }
  Write-Host "Import plugin manifest in Figma Desktop: $(Join-Path $FbDir 'plugin\manifest.json')"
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
