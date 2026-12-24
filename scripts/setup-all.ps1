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
  Write-Host "=== Setting up figma-bridge (figma-bridge, pure Rust) ==="
  $FbDir = Join-Path $RootDir "figma-bridge"
  & powershell -ExecutionPolicy Bypass -File (Join-Path $FbDir "setup.ps1")
  $BinPath = Join-Path $HOME ".local\bin\figma-bridge-mcp.exe"
  $OcCfg = Join-Path $HOME ".config\opencode\opencode.json"
  if (Test-Path $OcCfg) {
    Copy-Item $OcCfg "$OcCfg.bak.$(Get-Date -Format 'yyyyMMddHHmmss')"
    $Json = Get-Content $OcCfg -Raw | ConvertFrom-Json
    if (-not $Json.mcp) { $Json | Add-Member -NotePropertyName "mcp" -NotePropertyValue ([pscustomobject]@{}) }
    if (-not $Json.mcp.servers) { $Json.mcp | Add-Member -NotePropertyName "servers" -NotePropertyValue ([pscustomobject]@{}) }
    $Entry = [pscustomobject]@{ type = "local"; command = @($BinPath); disabled = $false }
    $Json.mcp.servers | Add-Member -NotePropertyName "figma-bridge" -NotePropertyValue $Entry -Force
    $JsonOut = $Json | ConvertTo-Json -Depth 20
    [System.IO.File]::WriteAllText($OcCfg, $JsonOut, [System.Text.UTF8Encoding]::new($false))
  }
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
