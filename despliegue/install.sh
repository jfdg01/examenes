#!/bin/bash
set -euo pipefail

if [ "$(id -u)" != 0 ]; then
    exec sudo "$0" "$@"
fi
here=$(cd "$(dirname "$0")" && pwd)
estudiantes=/var/lib/estudio/estudiantes

install -d -m 755 /etc/apt/keyrings
curl -fsSL https://pkg.cloudflare.com/cloudflare-public-v2.gpg -o /etc/apt/keyrings/cloudflare.gpg
curl -fsSL https://cli.github.com/packages/githubcli-archive-keyring.gpg -o /etc/apt/keyrings/githubcli.gpg
echo "deb [signed-by=/etc/apt/keyrings/cloudflare.gpg] https://pkg.cloudflare.com/cloudflared any main" > /etc/apt/sources.list.d/cloudflared.list
echo "deb [signed-by=/etc/apt/keyrings/githubcli.gpg] https://cli.github.com/packages stable main" > /etc/apt/sources.list.d/github-cli.list
install -m 644 "$here/52estudio-cloudflared" /etc/apt/apt.conf.d/
apt-get update -q
apt-get install -yq cloudflared gh jq curl bzip2 poppler-utils
. "$here/copia/binarios.sh"
instalar_restic

id estudio &>/dev/null || useradd --system --home-dir /var/lib/estudio --no-create-home --shell /usr/sbin/nologin estudio
install -d -m 755 -o estudio -g estudio /var/lib/estudio "$estudiantes"
install -d -m 755 /var/lib/estudio/releases

install -d -m 700 /etc/estudio
if [ ! -s /etc/estudio/github-token ]; then
    read -rsp "Token fine-grained de GitHub, de solo lectura de los repos públicos: " token
    echo
    install -m 600 /dev/null /etc/estudio/github-token
    printf '%s' "$token" > /etc/estudio/github-token
fi
if [ ! -s /etc/estudio/servidor.env ]; then
    read -rp "Team domain de Cloudflare Access (https://<equipo>.cloudflareaccess.com): " equipo
    read -rp "AUD de la aplicación de Access: " aud
    read -rp "URL de la cola de avisos: " avisos
    install -m 600 /dev/null /etc/estudio/servidor.env
    printf 'OPCIONES=--equipo %s --aud %s\nAVISOS=%s\n' "$equipo" "$aud" "$avisos" > /etc/estudio/servidor.env
fi
for destino in pc oracle; do
    if [ ! -s "/etc/estudio/restic-$destino" ]; then
        read -rsp "Contraseña de la copia en $destino, guarda una copia en tu gestor de contraseñas: " clave
        echo
        install -m 600 /dev/null "/etc/estudio/restic-$destino"
        printf '%s' "$clave" > "/etc/estudio/restic-$destino"
    fi
done
install -m 644 "$here/copia/destinos" /etc/estudio/copia.env
if [ ! -e "$estudiantes/estudiantes.toml" ]; then
    read -rp "Email del dueño: " email
    printf '[gara]\nemails = ["%s"]\n' "$email" > "$estudiantes/estudiantes.toml"
    install -d "$estudiantes/gara/prueba"
    cp -r "$here/../app/interfaz/prueba/"* "$estudiantes/gara/prueba/"
    chown -R estudio:estudio "$estudiantes"
fi

install -m 755 "$here/estudio-update.sh" /usr/local/sbin/estudio-update
install -m 755 "$here/estudio-aviso.sh" /usr/local/sbin/estudio-aviso
install -m 755 "$here/estudio-comprobar.sh" /usr/local/sbin/estudio-comprobar
install -m 755 "$here/copia/estudio-copia.sh" /usr/local/sbin/estudio-copia
install -m 644 "$here"/*.service "$here"/*.timer "$here"/*.path "$here"/copia/estudio-copia@* /etc/systemd/system/
systemctl daemon-reload
systemctl enable estudio.service estudio-update.timer estudio-estudiantes.path estudio-copia@pc.timer estudio-copia@oracle.timer
systemctl start estudio-update.timer estudio-estudiantes.path estudio-copia@pc.timer estudio-copia@oracle.timer
systemctl start estudio-update.service || true
if [ -e /var/lib/estudio/releases/actual ]; then
    systemctl restart estudio.service
fi

install -d -m 755 /etc/cloudflared
install -m 644 "$here/config.yml" /etc/cloudflared/config.yml
if [ ! -s /etc/cloudflared/estudio.json ]; then
    echo "Falta el túnel: crea el túnel estudio, copia sus credenciales a /etc/cloudflared/estudio.json, y corre otra vez este script." >&2
elif [ ! -e /etc/systemd/system/cloudflared.service ]; then
    cloudflared service install
else
    systemctl restart cloudflared.service
fi
systemctl --no-pager status estudio.service estudio-update.timer
