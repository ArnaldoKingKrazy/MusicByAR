#!/usr/bin/env bash
# Construye un AppImage de MusicByAR.
# Uso: ./scripts/build-appimage.sh
# Variables opcionales:
#   APPIMAGETOOL=/ruta/a/appimagetool   usa una herramienta concreta
#   ARCH=x86_64                        arquitectura objetivo (por defecto la del host)
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n1)"
if [ -z "$VERSION" ]; then
  echo "No se pudo leer la versión de Cargo.toml" >&2
  exit 1
fi

ARCH="${ARCH:-$(uname -m)}"
case "$ARCH" in
  x86_64|aarch64) ;;
  *) echo "Arquitectura no soportada por este script: $ARCH" >&2; exit 1 ;;
esac

BUILD_DIR="$ROOT/build"
APPDIR="$BUILD_DIR/AppDir"
DIST_DIR="$ROOT/dist"
OUTPUT="$DIST_DIR/musicbyar-${VERSION}-${ARCH}.AppImage"

echo "==> Compilando musicbyar ${VERSION} en modo release"
cargo build --release

echo "==> Montando AppDir en $APPDIR"
rm -rf "$APPDIR"
mkdir -p \
  "$APPDIR/usr/bin" \
  "$APPDIR/usr/share/musicbyar/static" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps"

install -m 755 "$ROOT/target/release/musicbyar" "$APPDIR/usr/bin/musicbyar"
install -m 644 "$ROOT/static/index.html" "$ROOT/static/styles.css" "$ROOT/static/app.js" \
  "$ROOT/static/icon.png" "$ROOT/static/icon.svg" "$APPDIR/usr/share/musicbyar/static/"

install -m 755 "$ROOT/packaging/AppRun" "$APPDIR/AppRun"
install -m 644 "$ROOT/packaging/musicbyar.desktop" "$APPDIR/musicbyar.desktop"
install -m 644 "$ROOT/packaging/musicbyar.desktop" "$APPDIR/usr/share/applications/musicbyar.desktop"
if [ -f "$ROOT/packaging/musicbyar.png" ]; then
  install -m 644 "$ROOT/packaging/musicbyar.png" "$APPDIR/musicbyar.png"
  install -m 644 "$ROOT/packaging/musicbyar.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/musicbyar.png"
elif [ -f "$ROOT/packaging/musicbyar.svg" ]; then
  install -m 644 "$ROOT/packaging/musicbyar.svg" "$APPDIR/musicbyar.svg"
else
  echo "Aviso: no hay icono en packaging/; el AppImage usará el icono por defecto" >&2
fi

TOOL="${APPIMAGETOOL:-}"
if [ -z "$TOOL" ]; then
  if command -v appimagetool >/dev/null 2>&1; then
    TOOL="$(command -v appimagetool)"
  else
    TOOL="$BUILD_DIR/appimagetool-${ARCH}.AppImage"
    if [ ! -x "$TOOL" ]; then
      echo "==> appimagetool no está instalado; descargando AppImage oficial en $TOOL"
      if ! command -v curl >/dev/null 2>&1; then
        echo "Error: instala appimagetool o curl (en CachyOS/Arch: paru -S appimagetool-bin)." >&2
        exit 1
      fi
      mkdir -p "$BUILD_DIR"
      curl -fL --retry 2 -o "$TOOL" \
        "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${ARCH}.AppImage"
      chmod +x "$TOOL"
    fi
  fi
fi

mkdir -p "$DIST_DIR"
echo "==> Generando $OUTPUT"
export ARCH
if [ -x "$TOOL" ] && file "$TOOL" | grep -q "AppImage"; then
  # --appimage-extract-and-run evita depender de FUSE en el entorno de compilación.
  "$TOOL" --appimage-extract-and-run "$APPDIR" "$OUTPUT"
else
  "$TOOL" "$APPDIR" "$OUTPUT"
fi
chmod +x "$OUTPUT"

echo "Listo: $OUTPUT"
ls -lh "$OUTPUT"
