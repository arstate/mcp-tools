#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MODE="${1:-all}"

case "$MODE" in
  all|--office|--figcraft|--figma-bridge) ;;
  *)
    echo "Usage: bash scripts/setup-all.sh [all|--office|--figcraft|--figma-bridge]"
    exit 1
    ;;
esac

if [ "$MODE" = "all" ] || [ "$MODE" = "--office" ]; then
  echo "=== Setting up office-mcp (office) ==="
  bash "$ROOT_DIR/office-mcp/scripts/setup.sh"
  echo ""
fi

if [ "$MODE" = "all" ] || [ "$MODE" = "--figcraft" ]; then
  echo "=== Setting up figcraft (figcraft) ==="
  bash "$ROOT_DIR/figcraft/scripts/setup.sh"
  echo ""
fi

if [ "$MODE" = "all" ] || [ "$MODE" = "--figma-bridge" ]; then
  echo "=== Setting up figma-bridge (figma-bridge) ==="
  bash "$ROOT_DIR/figma-bridge/setup.sh"
  OC_CFG="$HOME/.config/opencode/opencode.json"
  if [ -f "$OC_CFG" ]; then
    cp "$OC_CFG" "${OC_CFG}.bak.$(date +%Y%m%d%H%M%S)"
    python3 - "$OC_CFG" "$ROOT_DIR/figma-bridge/server/index.ts" << 'PY'
import json, shutil, sys
cfg_path, server_path = sys.argv[1], sys.argv[2]
bun_bin = shutil.which("bun") or "/home/arya/.bun/bin/bun"
with open(cfg_path, "r", encoding="utf-8") as f:
    data = json.load(f)
mcp = data.setdefault("mcp", {})
servers = mcp.setdefault("servers", {})
servers["figma-bridge"] = {
    "type": "local",
    "command": [bun_bin, server_path],
    "disabled": False
}
with open(cfg_path, "w", encoding="utf-8") as f:
    json.dump(data, f, indent=2)
    f.write("\n")
PY
  fi
  echo ""
fi

echo "=== Linking shared mcp-router skill ==="
if [ -d "$ROOT_DIR/skills/mcp-router" ]; then
  mkdir -p "$HOME/.agents/skills"
  ln -sfn "$ROOT_DIR/skills/mcp-router" "$HOME/.agents/skills/mcp-router"
fi

echo ""
echo "SETUP COMPLETE ($MODE)!"
