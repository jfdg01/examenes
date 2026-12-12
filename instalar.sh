#!/bin/sh
set -e
cd "$(dirname "$0")"
command -v rustup >/dev/null || { echo "Falta Rust: instálalo desde https://rustup.rs" >&2; exit 1; }
node -e 'process.exit(parseInt(process.versions.node) < 22 ? 1 : 0)' 2>/dev/null || { echo "Falta Node 22 o más nuevo" >&2; exit 1; }
rustup toolchain install
version=$(grep -A1 '^name = "wasm-bindgen"$' app/Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')
if [ "$(wasm-bindgen --version 2>/dev/null)" != "wasm-bindgen $version" ]; then
  cargo install wasm-bindgen-cli --version "$version" --locked
fi
(cd app/interfaz && npm ci)
if [ ! -d estudiantes-prueba/gara/prueba ]; then
  mkdir -p estudiantes-prueba/gara
  cp -r app/interfaz/prueba estudiantes-prueba/gara/prueba
fi
falta=""
for h in pdfinfo pdftoppm pdftotext ffmpeg; do
  command -v "$h" >/dev/null || falta="$falta $h"
done
if [ -n "$falta" ]; then
  echo "Para crear una materia faltan:$falta. Instala poppler y ffmpeg con el gestor de paquetes de tu sistema."
fi
