#!/usr/bin/env bash
# Linux installation of Velox (minimalist Telegram client in Rust).
# Installs the binary into ~/.local/bin and adds a menu entry.
# Usage: ./install.sh
set -euo pipefail

BIN="${TG_BIN:-$(dirname "$0")/target/release/velox}"
PREFIX="${PREFIX:-$HOME/.local}"

if [[ ! -x "$BIN" ]]; then
    echo "Binary not found: $BIN" >&2
    echo "Build it first: cargo build --release" >&2
    exit 1
fi

BINDIR="$PREFIX/bin"
APPDIR="$PREFIX/share/applications"
ICONDIR="$PREFIX/share/icons/hicolor/64x64/apps"
DEST="$BINDIR/velox"

install -d "$BINDIR" "$APPDIR" "$ICONDIR"
install -m 0755 "$BIN" "$DEST"

cat > "$APPDIR/velox.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Velox
Comment=Minimalist Telegram client in Rust
Exec=$DEST
Terminal=false
Categories=Network;Chat;
StartupNotify=true
EOF

# Icon: the Velox "Velocity" brand mark (lightning plane + speed trails).
# Kept inline so the .desktop entry never shows a blank image. Mirrors assets/icon.svg.
ICON="$ICONDIR/velox.svg"
cat > "$ICON" <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#0F2233"/>
      <stop offset="1" stop-color="#0A1119"/>
    </linearGradient>
    <linearGradient id="bolt" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#7FE0FF"/>
      <stop offset="1" stop-color="#3390EC"/>
    </linearGradient>
  </defs>
  <rect x="16" y="16" width="480" height="480" rx="104" fill="url(#bg)"/>
  <!-- speed trails -->
  <path d="M92 210 L242 210" stroke="#3390EC" stroke-opacity="0.35" stroke-width="10" stroke-linecap="round"/>
  <path d="M118 258 L268 258" stroke="#6D6ADC" stroke-opacity="0.45" stroke-width="10" stroke-linecap="round"/>
  <path d="M92 306 L210 306" stroke="#3390EC" stroke-opacity="0.25" stroke-width="10" stroke-linecap="round"/>
  <!-- lightning plane -->
  <path d="M244 118 L354 248 L296 244 L336 386 L196 252 L258 258 Z" fill="url(#bolt)"/>
  <path d="M244 118 L296 244 L258 258 Z" fill="#FFFFFF" fill-opacity="0.85"/>
  <circle cx="392" cy="132" r="9" fill="#FF8F40"/>
</svg>

EOF

# Refresh the application menu if the tool is available.
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPDIR" 2>/dev/null || true
fi

echo "Installed: $DEST"
echo "Menu entry: $APPDIR/velox.desktop"
echo "Launch with: velox (or from the application menu)."
