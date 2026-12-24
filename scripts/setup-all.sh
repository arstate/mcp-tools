#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MODE="${1:-all}"

if [ "$MODE" = "all" ] || [ "$MODE" = "--office" ]; then
  echo "=== Setting up artcraft-office-mcp (office) ==="
  bash "$ROOT_DIR/artcraft-office-mcp/scripts/setup.sh"
  echo ""
fi

if [ "$MODE" = "all" ] || [ "$MODE" = "--figcraft" ]; then
  echo "=== Setting up artcraft-figcraft-mcp (figcraft) ==="
  bash "$ROOT_DIR/artcraft-figcraft-mcp/scripts/setup.sh"
  echo ""
fi

echo "=== Linking shared mcp-router skill ==="
if [ -d "$ROOT_DIR/skills/mcp-router" ]; then
  mkdir -p "$HOME/.agents/skills"
  ln -sfn "$ROOT_DIR/skills/mcp-router" "$HOME/.agents/skills/mcp-router"
fi

echo ""
echo "SETUP COMPLETE ($MODE)!"
