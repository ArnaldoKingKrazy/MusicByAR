#!/usr/bin/env bash
# Instala MusicByAR para el usuario actual en ~/.local.
# Uso: ./scripts/install.sh   (PREFIX=/otra/ruta para cambiarlo)
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
PREFIX="${PREFIX:-$HOME/.local}"
BIN_DIR="$PREFIX/bin"
SHARE_DIR="$PREFIX/share/musicbyar"
DATA_DIR="$PREFIX/share"

echo "==> Compilando MusicByAR (release)"
cargo build --release --manifest-path "$ROOT/Cargo.toml"

echo "==> Instalando en $PREFIX"
install -Dm755 "$ROOT/target/release/musicbyar" "$BIN_DIR/musicbyar"
install -d "$SHARE_DIR/static"
install -m644 "$ROOT/static/index.html" "$ROOT/static/styles.css" \
  "$ROOT/static/app.js" "$ROOT/static/icon.png" "$ROOT/static/icon.svg" \
  "$SHARE_DIR/static/"
for size in 32 48 64 128 256; do
  install -Dm644 "$ROOT/packaging/icons/musicbyar-$size.png" \
    "$DATA_DIR/icons/hicolor/${size}x${size}/apps/musicbyar.png"
done
install -Dm644 "$ROOT/packaging/musicbyar.svg" \
  "$DATA_DIR/icons/hicolor/scalable/apps/musicbyar.svg"

mkdir -p "$DATA_DIR/applications"
sed "s|^Exec=musicbyar|Exec=$BIN_DIR/musicbyar|" \
  "$ROOT/packaging/musicbyar.desktop" \
  > "$DATA_DIR/applications/musicbyar.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$DATA_DIR/applications" || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f "$DATA_DIR/icons/hicolor" || true
fi
if command -v kbuildsycoca6 >/dev/null 2>&1; then
  kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
fi

echo "Listo. Ejecuta: $BIN_DIR/musicbyar"
echo "La integración con el sistema también se puede activar o quitar"
echo "desde Ajustes → General dentro de la aplicación."
