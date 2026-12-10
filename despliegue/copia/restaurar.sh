#!/bin/bash
set -euo pipefail

if [ "$(id -u)" != 0 ]; then
    exec sudo "$0" "$@"
fi
destino=${1:?uso: restaurar.sh <pc|oracle> <directorio> [--comparar]}
directorio=${2:?uso: restaurar.sh <pc|oracle> <directorio> [--comparar]}
. "$(dirname "$0")/destinos"
estudiantes=/var/lib/estudio/estudiantes

export RESTIC_REPOSITORY=rest:http://${!destino}:8000/garaserver/
export RESTIC_PASSWORD_FILE=/etc/estudio/restic-$destino
export RESTIC_REST_USERNAME=garaserver
RESTIC_REST_PASSWORD=$(cat "$RESTIC_PASSWORD_FILE")
export RESTIC_REST_PASSWORD

restic restore "latest:$estudiantes" --target "$directorio"
restic check
if [ "${3:-}" = --comparar ]; then
    diff -r "$directorio" "$estudiantes"
fi
