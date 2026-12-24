#!/usr/bin/env bash
# ==============================================================================
# Figma Bridge MCP (Pure Rust) — Build, Install & Verification Script
# ==============================================================================
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
INSTALL_DIR="${HOME}/.local/bin"
BIN_NAME="figma-bridge-mcp"
BIN_PATH="${INSTALL_DIR}/${BIN_NAME}"

echo "=== Figma Bridge MCP (Pure Rust) Setup ==="

# 1. Require Cargo / Rust toolchain
if ! command -v cargo >/dev/null 2>&1; then
    echo "[ERROR] cargo not found. Install Rust from https://rustup.rs"
    exit 1
fi
echo "[OK] cargo: $(cargo --version)"

# 2. Build release binary
echo "[1/4] Building ${BIN_NAME} (release)..."
(cd "$REPO_DIR" && cargo build --release --locked 2>/dev/null || cargo build --release)

# 3. Install binary
echo "[2/4] Installing to ${BIN_PATH}..."
mkdir -p "$INSTALL_DIR"
cp "$REPO_DIR/target/release/${BIN_NAME}" "$BIN_PATH"
chmod +x "$BIN_PATH"

# 4. Verify pre-built plugin bundle
echo "[3/4] Checking Figma Desktop plugin dist/..."
if [ ! -f "$REPO_DIR/plugin/dist/code.js" ] || [ ! -f "$REPO_DIR/plugin/dist/ui.html" ]; then
    if command -v bun >/dev/null 2>&1; then
        (cd "$REPO_DIR/plugin" && [ -d node_modules ] || bun install && bun run build)
    else
        echo "[WARN] plugin/dist/ missing and bun not installed. Run 'bun install && bun run build' inside plugin/."
    fi
else
    echo "[OK] Pre-built plugin/dist/ ready."
fi

# 5. Self-check & internal MCP smoke test
echo "[4/4] Running self-check and smoke test..."
"$BIN_PATH" --self-check
"$BIN_PATH" --smoke

MANIFEST_PATH="$REPO_DIR/plugin/manifest.json"
echo ""
echo "=== Ready! ==="
echo "1. Figma Desktop -> Plugins -> Development -> Import plugin from manifest:"
echo "   ${MANIFEST_PATH}"
echo "2. Relay (ws://127.0.0.1:4395) auto-starts on first MCP tool call."
echo "   Manual start: ${BIN_PATH} --relay"
echo "3. MCP config:"
cat <<EOF
{
  "mcpServers": {
    "figma-bridge": {
      "command": "${BIN_PATH}"
    }
  }
}
EOF
