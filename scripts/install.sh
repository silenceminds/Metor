#!/usr/bin/env sh
# Metor 2 One-Line Installer for macOS & Linux
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/silenceminds/Metor/main/scripts/install.sh | sh

set -eu

REPO="silenceminds/Metor"
INSTALL_DIR="${METOR_HOME:-$HOME/.metor}/bin"
mkdir -p "$INSTALL_DIR"

OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH="$(uname -m)"

case "$OS" in
  linux*)  PLATFORM="linux" ;;
  darwin*) PLATFORM="macos" ;;
  *)       PLATFORM="unknown" ;;
esac

case "$ARCH" in
  x86_64|amd64)  ARCH_NAME="x86_64" ;;
  arm64|aarch64) ARCH_NAME="aarch64" ;;
  *)             ARCH_NAME="unknown" ;;
esac

printf '\n  m  Installing Metor 2 (forge / metor)...\n'
printf '     Target: %s\n\n' "$INSTALL_DIR"

INSTALLED=0

# 1. Try downloading the latest prebuilt binary from GitHub Releases
if [ "$PLATFORM" != "unknown" ] && [ "$ARCH_NAME" != "unknown" ] && command -v curl >/dev/null 2>&1; then
  ASSET_URL="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" 2>/dev/null \
    | grep -o "https://github.com/${REPO}/releases/download/[^\"]*${PLATFORM}-${ARCH_NAME}[^\"]*\.tar\.gz" \
    | head -n 1 || true)"

  if [ -n "$ASSET_URL" ]; then
    TMP_DIR="$(mktemp -d)"
    printf '  -> Downloading %s...\n' "$ASSET_URL"
    curl -fsSL "$ASSET_URL" -o "$TMP_DIR/metor.tar.gz"
    tar -xzf "$TMP_DIR/metor.tar.gz" -C "$TMP_DIR"
    if [ -f "$TMP_DIR/metor" ]; then
      cp "$TMP_DIR/metor" "$INSTALL_DIR/metor"
      cp "$TMP_DIR/metor" "$INSTALL_DIR/forge"
      chmod +x "$INSTALL_DIR/metor" "$INSTALL_DIR/forge"
      INSTALLED=1
    fi
    rm -rf "$TMP_DIR"
  fi
fi

# 2. Fallback: install via cargo install --git (no manual git clone needed)
if [ "$INSTALLED" -eq 0 ]; then
  if ! command -v cargo >/dev/null 2>&1; then
    printf '  [ERROR] No prebuilt binary found for %s-%s and cargo is not installed.\n' "$PLATFORM" "$ARCH_NAME"
    printf '  Install Rust from https://rustup.rs and re-run this installer.\n'
    exit 1
  fi
  printf '  -> Installing via cargo install --git https://github.com/%s.git ...\n' "$REPO"
  cargo install --git "https://github.com/${REPO}.git" --force
  CARGO_BIN="${CARGO_HOME:-$HOME/.cargo}/bin"
  if [ -f "$CARGO_BIN/metor" ]; then
    cp "$CARGO_BIN/metor" "$INSTALL_DIR/metor"
    cp "$CARGO_BIN/metor" "$INSTALL_DIR/forge"
    chmod +x "$INSTALL_DIR/metor" "$INSTALL_DIR/forge"
    INSTALLED=1
  fi
fi

# 3. Add ~/.metor/bin to shell profile hint
PROFILE_MSG="export PATH=\"$INSTALL_DIR:\$PATH\""
for rc in "$HOME/.bashrc" "$HOME/.zshrc" "$HOME/.profile"; do
  if [ -f "$rc" ] && ! grep -q "$INSTALL_DIR" "$rc" 2>/dev/null; then
    printf '\n# Metor 2\n%s\n' "$PROFILE_MSG" >> "$rc"
    printf '  -> Added %s to %s\n' "$INSTALL_DIR" "$rc"
    break
  fi
done

printf '\n  Metor 2 is installed!\n'
printf '  Open a new terminal (or run: %s), then try:\n' "$PROFILE_MSG"
printf '    forge doctor\n'
printf '    forge new my_server\n'
printf '    forge std\n\n'
