#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

echo "=== [1/2] Setting up artcraft-office-mcp ==="
bash "$ROOT_DIR/artcraft-office-mcp/scripts/setup.sh"

echo ""
echo "=== [2/2] Setting up artcraft-figcraft-mcp ==="
bash "$ROOT_DIR/artcraft-figcraft-mcp/scripts/setup.sh"

echo ""
echo "ALL MCP TOOLS INSTALLED & REGISTERED!"
