#!/bin/bash
set -euo pipefail

destino=$1
. /etc/estudio/copia.env
host=${!destino}
marca=/var/lib/estudio/copia-$destino

if [ "$destino" = pc ]; then
    if [ -n "$(find "$marca" -mmin -1200 2>/dev/null)" ]; then
        exit 0
    fi
    if ! tailscale ping -c 1 --timeout 10s "$host" >/dev/null; then
        echo "El PC no responde en la tailnet"
        exit 0
    fi
fi

export RESTIC_REPOSITORY=rest:http://$host:8000/garaserver/
export RESTIC_PASSWORD_FILE=$CREDENTIALS_DIRECTORY/restic
export RESTIC_REST_USERNAME=garaserver
RESTIC_REST_PASSWORD=$(cat "$RESTIC_PASSWORD_FILE")
export RESTIC_REST_PASSWORD

restic cat config >/dev/null 2>&1 || restic init
restic backup --retry-lock 30m --host garaserver /var/lib/estudio/estudiantes
touch "$marca"
