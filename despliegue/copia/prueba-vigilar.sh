#!/bin/bash
set -euo pipefail

script=$(cd "$(dirname "$0")" && pwd)/estudio-destino.sh
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
mkdir -p "$t/bin" "$t/estado" "$t/repo/snapshots"
printf '#!/bin/sh\necho "$1" >> "%s/avisos"\n' "$t" > "$t/bin/estudio-aviso"
chmod +x "$t/bin/estudio-aviso"
touch "$t/repo/config" "$t/avisos"
touch -d '-30 hours' "$t/repo/snapshots/viejo"
export PATH=$t/bin:$PATH REPO=$t/repo STATE_DIRECTORY=$t/estado CREDENTIALS_DIRECTORY=$t MAX_HORAS=26

avisos() { wc -l < "$t/avisos"; }
fallo() { echo "FALLO: $1" >&2; exit 1; }

bash "$script" vigilar
[ "$(avisos)" = 0 ] || fallo "avisa con el PC recién encendido"

echo $(($(date +%s) - 3 * 3600)) > "$t/estado/encendido"
bash "$script" vigilar
[ "$(avisos)" = 1 ] || fallo "no avisa con el PC 3 h encendido y un snapshot de 30 h"

bash "$script" vigilar
[ "$(avisos)" = 1 ] || fallo "repite el aviso del mismo snapshot"

touch -d "-29 hours" "$t/repo/snapshots/otro"
touch -d '-3 hours' "$t/estado/latido"
bash "$script" vigilar
[ "$(avisos)" = 1 ] || fallo "avisa tras una pausa de 3 h, con el PC recién despierto"

echo "vigilar: ok"
