$ErrorActionPreference = "Stop"

$RepoDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$Arch = if ([Environment]::Is64BitOperatingSystem) {
  if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "arm64" } else { "x64" }
} else { "x86" }

Write-Host "[1/5] Detected Windows ($Arch)"

$AgentsDir = Join-Path $HOME "Documents\ArtCraft\Agents\FigCraft"
New-Item -ItemType Directory -Force -Path $AgentsDir | Out-Null

$LocalBin = Join-Path $HOME ".local\bin"
New-Item -ItemType Directory -Force -Path $LocalBin | Out-Null

Write-Host "[2/5] Installing FigCraft..."
$OutDir = Join-Path $env:LOCALAPPDATA "Programs\ArtCraft\figcraft"
if (Test-Path $OutDir) {
  Write-Host "  [skip] figcraft already present at $OutDir"
} else {
  $Rel = Invoke-RestMethod "https://api.github.com/repos/storytold/figcraft/releases/latest"
  $Tag = $Rel.tag_name
  $Ver = $Tag.TrimStart("v")
  $ZipName = "figcraft-$Ver-windows-$Arch-portable.zip"
  $Base = "https://github.com/storytold/figcraft/releases/download/$Tag"
  $Tmp = Join-Path $env:TEMP "figcraft-setup"
  New-Item -ItemType Directory -Force -Path $Tmp | Out-Null
  $ZipPath = Join-Path $Tmp $ZipName
  $SumPath = Join-Path $Tmp "SHA256SUMS.txt"
  Write-Host "  [dl] $ZipName ($Tag)"
  Invoke-WebRequest -UseBasicParsing "$Base/SHA256SUMS.txt" -OutFile $SumPath
  Invoke-WebRequest -UseBasicParsing "$Base/$ZipName" -OutFile $ZipPath
  $EscapedZip = [regex]::Escape($ZipName)
  $MatchLine = Select-String -Path $SumPath -Pattern " [ *]?$EscapedZip$" | Select-Object -First 1
  if (-not $MatchLine) { throw "Checksum entry not found for $ZipName" }
  $Expected = ($MatchLine.Line -split '\s+')[0].ToLower()
  $Actual = (Get-FileHash $ZipPath -Algorithm SHA256).Hash.ToLower()
  if ($Expected -ne $Actual) { throw "SHA256 mismatch for $ZipName" }
  Expand-Archive -Path $ZipPath -DestinationPath $OutDir -Force
  Remove-Item -Recurse -Force $Tmp
}

Write-Host "[3/5] Building artcraft-figcraft-mcp..."
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
  throw "Rust/cargo not found. Install from https://rustup.rs first."
}
Push-Location $RepoDir
cargo build --release
Pop-Location
$BinDst = Join-Path $LocalBin "artcraft-figcraft-mcp.exe"
Copy-Item (Join-Path $RepoDir "target\release\artcraft-figcraft-mcp.exe") $BinDst -Force

Write-Host "[4/5] Registering MCP 'figcraft' in OpenCode config..."
$OcCfg = Join-Path $HOME ".config\opencode\opencode.json"
if (Test-Path $OcCfg) {
  Copy-Item $OcCfg "$OcCfg.bak.$(Get-Date -Format 'yyyyMMddHHmmss')"
  $Json = Get-Content $OcCfg -Raw | ConvertFrom-Json
  if (-not $Json.mcp) { $Json | Add-Member -NotePropertyName "mcp" -NotePropertyValue ([pscustomobject]@{}) }
  if (-not $Json.mcp.servers) { $Json.mcp | Add-Member -NotePropertyName "servers" -NotePropertyValue ([pscustomobject]@{}) }
  $Entry = [pscustomobject]@{ type = "local"; command = @($BinDst); disabled = $false }
  $Json.mcp.servers | Add-Member -NotePropertyName "figcraft" -NotePropertyValue $Entry -Force
  $JsonOut = $Json | ConvertTo-Json -Depth 20
  [System.IO.File]::WriteAllText($OcCfg, $JsonOut, [System.Text.UTF8Encoding]::new($false))
}

Write-Host "[4.5/5] Installing artcraft-figcraft agent skill..."
$SkillSrc = Join-Path $RepoDir "skills\artcraft-figcraft"
$SkillDst = Join-Path $HOME ".agents\skills\artcraft-figcraft"
if (Test-Path $SkillSrc) {
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $SkillDst) | Out-Null
  Copy-Item $SkillSrc $SkillDst -Recurse -Force
}

Write-Host "[5/5] Self-check:"
& $BinDst --self-check
Write-Host ""
Write-Host "DONE! Live FigCraft GUI auto-launches & attaches automatically via --control (no 1-time click needed)."
