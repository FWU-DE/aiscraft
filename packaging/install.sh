#!/usr/bin/env bash
# Install AIS.ChatCraft for the current user (no sudo): binaries in ~/.local/bin, the launcher
# entry and icons under ~/.local/share (Linux only). Run from the repository root.
# On macOS the DMG from the releases page or packaging/macos/package.sh gives a real app bundle.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p aiscraft -p aiscraft-cli -p aiscraft-preview
bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
# `install -D` creates the target folder only with GNU coreutils; on macOS it means something else.
put() {
  mkdir -p "$(dirname "$3")"
  install -m "$1" "$2" "$3"
}
put 755 target/release/aiscraft "$bin/aiscraft"
put 755 target/release/aiscraft-cli "$bin/aiscraft-cli"
put 755 target/release/aiscraft-preview "$bin/aiscraft-preview"
if [ "$(uname -s)" = Darwin ]; then
  # Launcher entries and icon themes are a Linux desktop matter.
  echo "AIS.ChatCraft installiert: $bin/aiscraft"
  exit 0
fi
put 644 packaging/linux/ai.uds.aischatcraft.desktop "$share/applications/ai.uds.aischatcraft.desktop"
put 644 packaging/icons/aischatcraft.svg "$share/icons/hicolor/scalable/apps/ai.uds.aischatcraft.svg"
for s in 32 48 64 128 256 512; do
  put 644 "packaging/icons/aischatcraft-$s.png" "$share/icons/hicolor/${s}x${s}/apps/ai.uds.aischatcraft.png"
done
command -v update-desktop-database >/dev/null && update-desktop-database "$share/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$share/icons/hicolor" || true
echo "AIS.ChatCraft installiert: $bin/aiscraft (Starter: AIS.ChatCraft)"
