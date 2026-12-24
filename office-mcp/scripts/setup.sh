#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH="$(uname -m)"
case "$ARCH" in
  x86_64|amd64) ARCH="x86_64" ;;
  arm64|aarch64) ARCH="aarch64" ;;
  *) echo "Unsupported arch: $ARCH"; exit 1 ;;
esac

echo "[1/5] Detected device: OS=$OS ARCH=$ARCH"

mkdir -p "$HOME/.local/bin" "$HOME/Documents/ArtCraft/Agents/"{WordCraft,GridCraft,DeckCraft,PdfCraft}

install_rust_if_missing() {
  export PATH="$HOME/.cargo/bin:$PATH"
  if command -v cargo >/dev/null 2>&1; then
    return 0
  fi
  echo "[*] Rust/cargo not found. Installing rustup..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  export PATH="$HOME/.cargo/bin:$PATH"
}

download_and_verify() {
  local repo="$1"
  local cli_bin="$2"
  if [ -x "$HOME/.local/bin/$cli_bin" ] || command -v "$cli_bin" >/dev/null 2>&1; then
    echo "  [skip] $cli_bin already installed"
    return 0
  fi

  local tag
  tag="$(curl -sL "https://api.github.com/repos/storytold/${repo}/releases/latest" | python3 -c "import sys,json; print(json.load(sys.stdin)['tag_name'])")"
  local ver="${tag#v}"
  local tmp_dir="/tmp/opencode/artcraft-setup-${repo}"
  mkdir -p "$tmp_dir"

  if [ "$OS" = "linux" ]; then
    local prefix="$repo"
    [ "$repo" = "craft-launcher" ] && prefix="artcraft-launcher"
    local pkg="${prefix}-${ver}-linux-${ARCH}.tar.gz"
    local base="https://github.com/storytold/${repo}/releases/download/${tag}"
    echo "  [dl] $pkg ($tag)"
    curl -fsSL "$base/SHA256SUMS.txt" -o "$tmp_dir/SHA256SUMS.txt"
    curl -fsSL "$base/$pkg" -o "$tmp_dir/$pkg"
    local expected actual
    expected="$(grep -E " [ *]?${pkg//./\\.}$" "$tmp_dir/SHA256SUMS.txt" | awk '{print $1}' | head -n1)"
    actual="$(sha256sum "$tmp_dir/$pkg" | awk '{print $1}')"
    if [ -z "$expected" ] || [ "$expected" != "$actual" ]; then
      echo "  [ERR] SHA256 mismatch for $pkg"
      exit 1
    fi
    tar -xzf "$tmp_dir/$pkg" --strip-components=1 -C "$HOME/.local/"
  elif [ "$OS" = "darwin" ]; then
    echo "  [info] macOS: download DMG/CLI zip from https://github.com/storytold/${repo}/releases/tag/${tag} or use ArtCraft Launcher."
  fi
  rm -rf "$tmp_dir"
}

echo "[2/5] Installing ArtCraft Office + PDF + Launcher..."
download_and_verify "craft-launcher" "artcraft-launcher"
download_and_verify "wordcraft" "wordcraft-cli"
download_and_verify "gridcraft" "gridcraft-cli"
download_and_verify "deckcraft" "deckcraft-cli"
download_and_verify "pdfcraft" "pdfcraft-cli"

echo "[3/5] Building artcraft-office-mcp..."
install_rust_if_missing
(cd "$REPO_DIR" && cargo build --release)
install -m 755 "$REPO_DIR/target/release/artcraft-office-mcp" "$HOME/.local/bin/artcraft-office-mcp"

echo "[4/5] Registering MCP 'office' in OpenCode config..."
OC_CFG="$HOME/.config/opencode/opencode.json"
if [ -f "$OC_CFG" ]; then
  cp "$OC_CFG" "${OC_CFG}.bak.$(date +%Y%m%d%H%M%S)"
  python3 - "$OC_CFG" "$HOME/.local/bin/artcraft-office-mcp" << 'PY'
import json, sys
cfg_path, bin_path = sys.argv[1], sys.argv[2]
with open(cfg_path, "r", encoding="utf-8") as f:
    data = json.load(f)
mcp = data.setdefault("mcp", {})
servers = mcp.setdefault("servers", {})
servers["office"] = {
    "type": "local",
    "command": [bin_path],
    "disabled": False
}
with open(cfg_path, "w", encoding="utf-8") as f:
    json.dump(data, f, indent=2)
    f.write("\n")
PY
else
  echo "  [warn] $OC_CFG not found; skipping OpenCode patch"
fi

echo "[4.5/5] Linking artcraft-office agent skill..."
if [ -d "$REPO_DIR/skills/artcraft-office" ]; then
  mkdir -p "$HOME/.agents/skills"
  ln -sfn "$REPO_DIR/skills/artcraft-office" "$HOME/.agents/skills/artcraft-office"
fi

echo "[5/5] Self-check:"
"$HOME/.local/bin/artcraft-office-mcp" --self-check
echo ""
echo "DONE! Last 1-time user step for live GUI editing:"
echo "  Open ArtCraft Launcher -> Settings -> AI agents -> Enable 'Let AI agents use Craft apps'"
echo "  (or inside WordCraft/GridCraft/PdfCraft: File -> Options -> Agents -> Let AI agents use this window)"
