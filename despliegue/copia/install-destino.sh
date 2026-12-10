#!/bin/bash
set -euo pipefail

if [ "$(id -u)" != 0 ]; then
    exec sudo "$0" "$@"
fi
here=$(cd "$(dirname "$0")" && pwd)
destino=${1:-}
case $destino in
pc) dir=/mnt/ssd/estudio-copia max_horas=26 limite_gb=20 ;;
oracle) dir=/var/lib/estudio-copia max_horas=36 limite_gb=15 ;;
*)
    echo "uso: install-destino.sh <pc|oracle>" >&2
    exit 1
    ;;
esac
. "$here/destinos"
. "$here/binarios.sh"

apt-get install -yq apache2-utils curl bzip2
instalar_restic
instalar_rest_server

id estudio-copia &>/dev/null || useradd --system --home-dir / --no-create-home --shell /usr/sbin/nologin estudio-copia
install -d -m 700 -o estudio-copia -g estudio-copia "$dir"

install -d -m 755 /etc/estudio
if [ ! -s /etc/estudio/restic ]; then
    read -rsp "Contraseña de la copia en $destino, la de /etc/estudio/restic-$destino en garaserver: " clave
    echo
    install -m 600 /dev/null /etc/estudio/restic
    printf '%s' "$clave" > /etc/estudio/restic
fi
install -m 640 -g estudio-copia /dev/null /etc/estudio/htpasswd
htpasswd -iB /etc/estudio/htpasswd garaserver < /etc/estudio/restic

avisos=$(sed -n 's/^AVISOS=//p' /etc/estudio/destino.env 2>/dev/null || true)
[ -n "$avisos" ] || read -rp "URL de la cola de avisos: " avisos
install -m 600 /dev/null /etc/estudio/destino.env
printf 'DIR=%s\nREPO=%s/garaserver\nESCUCHA=%s\nMAX_HORAS=%s\nLIMITE_GB=%s\nAVISOS=%s\n' \
    "$dir" "$dir" "${!destino}" "$max_horas" "$limite_gb" "$avisos" > /etc/estudio/destino.env

install -m 755 "$here/estudio-destino.sh" /usr/local/sbin/estudio-destino
install -m 755 "$here/../estudio-aviso.sh" /usr/local/sbin/estudio-aviso
install -m 644 "$here/estudio-rest-server.service" "$here"/estudio-destino@* "$here/../estudio-aviso@.service" /etc/systemd/system/
systemctl daemon-reload
systemctl enable estudio-rest-server.service estudio-destino@mantener.timer estudio-destino@comprobar.timer estudio-destino@vigilar.timer
systemctl start estudio-destino@mantener.timer estudio-destino@comprobar.timer estudio-destino@vigilar.timer
systemctl restart estudio-rest-server.service

cat <<FIN
Añade esta regla a la ACL de Tailscale:
{"action": "accept", "src": ["$garaserver"], "dst": ["${!destino}:8722"]}
FIN
