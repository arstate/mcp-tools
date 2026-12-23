$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)

Write-Host "=== [1/2] Setting up artcraft-office-mcp ==="
& powershell -ExecutionPolicy Bypass -File (Join-Path $RootDir "artcraft-office-mcp\scripts\setup.ps1")

Write-Host ""
Write-Host "=== [2/2] Setting up artcraft-figcraft-mcp ==="
& powershell -ExecutionPolicy Bypass -File (Join-Path $RootDir "artcraft-figcraft-mcp\scripts\setup.ps1")

Write-Host ""
Write-Host "ALL MCP TOOLS INSTALLED & REGISTERED!"
