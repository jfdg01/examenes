#!/bin/bash
set -euo pipefail

export RESTIC_REPOSITORY=$REPO
export RESTIC_PASSWORD_FILE=$CREDENTIALS_DIRECTORY/restic
[ -e "$REPO/config" ] || exit 0

case $1 in
mantener)
    restic forget --retry-lock 30m --keep-daily 7 --keep-weekly 4 --keep-monthly 12 --prune
    bytes=$(du -sb "$REPO" | cut -f1)
    if [ "$bytes" -gt $((LIMITE_GB * 1000 ** 3)) ]; then
        estudio-aviso "examenes: la copia en $(hostname) pasa de $LIMITE_GB GB, abre una issue sobre un destino más grande"
    fi
    ;;
comprobar)
    restic check --retry-lock 30m --read-data-subset=10%
    ;;
vigilar)
    estado=$STATE_DIRECTORY
    ahora=$(date +%s)
    latido=$(stat -c %Y "$estado/latido" 2>/dev/null || echo 0)
    if [ $((ahora - latido)) -gt 5400 ] || [ ! -s "$estado/encendido" ]; then
        echo "$ahora" > "$estado/encendido"
    fi
    touch "$estado/latido"
    [ $((ahora - $(cat "$estado/encendido"))) -ge 7200 ] || exit 0
    ultimo=$(ls -t "$REPO/snapshots" | head -1)
    [ -n "$ultimo" ] || exit 0
    horas=$(((ahora - $(stat -c %Y "$REPO/snapshots/$ultimo")) / 3600))
    [ "$horas" -ge "$MAX_HORAS" ] || exit 0
    [ "$ultimo" != "$(cat "$estado/avisado" 2>/dev/null)" ] || exit 0
    echo "$ultimo" > "$estado/avisado"
    estudio-aviso "examenes: el último snapshot en $(hostname) tiene $horas h"
    ;;
esac
