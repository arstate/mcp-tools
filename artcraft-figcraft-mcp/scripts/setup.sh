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
mkdir -p "$HOME/.local/bin" "$HOME/Documents/ArtCraft/Agents/FigCraft"

install_rust_if_missing() {
  export PATH="$HOME/.cargo/bin:$PATH"
  if command -v cargo >/dev/null 2>&1; then
    return 0
  fi
  echo "[*] Rust/cargo not found. Installing rustup..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  export PATH="$HOME/.cargo/bin:$PATH"
}

download_figcraft() {
  if [ -x "$HOME/.local/bin/figcraft-cli" ] || command -v figcraft-cli >/dev/null 2>&1; then
    echo "  [skip] figcraft-cli already installed"
    return 0
  fi
  local tag ver tmp_dir
  tag="$(curl -fsSL "https://api.github.com/repos/storytold/figcraft/releases/latest" | python3 -c "import sys,json; print(json.load(sys.stdin)['tag_name'])")"
  ver="${tag#v}"
  tmp_dir="/tmp/opencode/figcraft-setup"
  mkdir -p "$tmp_dir"

  if [ "$OS" = "linux" ]; then
    local pkg="figcraft-${ver}-linux-${ARCH}.tar.gz"
    local base="https://github.com/storytold/figcraft/releases/download/${tag}"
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
    local pkg="figcraft-cli-${ver}-macos-universal.zip"
    local base="https://github.com/storytold/figcraft/releases/download/${tag}"
    echo "  [dl] $pkg ($tag)"
    curl -fsSL "$base/SHA256SUMS.txt" -o "$tmp_dir/SHA256SUMS.txt"
    curl -fsSL "$base/$pkg" -o "$tmp_dir/$pkg"
    local expected actual
    expected="$(grep -E " [ *]?${pkg//./\\.}$" "$tmp_dir/SHA256SUMS.txt" | awk '{print $1}' | head -n1)"
    actual="$(shasum -a 256 "$tmp_dir/$pkg" | awk '{print $1}')"
    if [ -z "$expected" ] || [ "$expected" != "$actual" ]; then
      echo "  [ERR] SHA256 mismatch for $pkg"
      exit 1
    fi
    unzip -qo "$tmp_dir/$pkg" -d "$HOME/.local/bin"
    echo "  [info] macOS GUI app: install figcraft-${ver}-macos-universal.dmg from https://github.com/storytold/figcraft/releases/tag/${tag}"
  fi
  rm -rf "$tmp_dir"
}

echo "[2/5] Installing FigCraft..."
download_figcraft

echo "[3/5] Building artcraft-figcraft-mcp..."
install_rust_if_missing
(cd "$REPO_DIR" && cargo build --release)
install -m 755 "$REPO_DIR/target/release/artcraft-figcraft-mcp" "$HOME/.local/bin/artcraft-figcraft-mcp"

echo "[4/5] Registering MCP 'figcraft' in OpenCode config..."
OC_CFG="$HOME/.config/opencode/opencode.json"
if [ -f "$OC_CFG" ]; then
  cp "$OC_CFG" "${OC_CFG}.bak.$(date +%Y%m%d%H%M%S)"
  python3 - "$OC_CFG" "$HOME/.local/bin/artcraft-figcraft-mcp" << 'PY'
import json, sys
cfg_path, bin_path = sys.argv[1], sys.argv[2]
with open(cfg_path, "r", encoding="utf-8") as f:
    data = json.load(f)
mcp = data.setdefault("mcp", {})
servers = mcp.setdefault("servers", {})
servers["figcraft"] = {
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

echo "[4.5/5] Linking artcraft-figcraft agent skill..."
if [ -d "$REPO_DIR/skills/artcraft-figcraft" ]; then
  mkdir -p "$HOME/.agents/skills"
  ln -sfn "$REPO_DIR/skills/artcraft-figcraft" "$HOME/.agents/skills/artcraft-figcraft"
fi

echo "[5/5] Self-check:"
"$HOME/.local/bin/artcraft-figcraft-mcp" --self-check
echo ""
echo "DONE! For live FigCraft GUI window control, enable: Preferences -> AI agents -> Let AI agents use FigCraft."
