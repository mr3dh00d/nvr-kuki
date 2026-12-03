#!/usr/bin/env bash
# Genera el icono de la app desde un SVG cuadrado: el .ico del ejecutable (16-256 px) y el RGBA de 64 px de la
# ventana. Uso: scripts/make-icon.sh assets/logo/<logo-final>.svg   (requiere rsvg-convert e ImageMagick `convert`)
set -euo pipefail
svg="${1:?uso: $0 logo.svg}"
out="$(dirname "$0")/../crates/nvr-app/assets"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
for size in 16 24 32 48 64 256; do
  rsvg-convert -w "$size" -h "$size" -b none "$svg" -o "$tmp/$size.png"
done
convert "$tmp"/{16,24,32,48,64,256}.png "$out/kuki.ico"
convert "$tmp/64.png" -depth 8 "rgba:$out/kuki-64.rgba"
cp "$tmp/256.png" "$out/kuki-256.png"
echo "listo: $out/kuki.ico, kuki-64.rgba, kuki-256.png desde $svg"
