#!/bin/bash
set -euo pipefail

repo=jfdg01/examenes
estado=/var/lib/estudio
dir=$estado/releases
GH_TOKEN=$(cat "$CREDENTIALS_DIRECTORY/github-token")
export GH_TOKEN
actual=$(readlink "$dir/actual" || true)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export GH_CONFIG_DIR=$work/gh

api() {
    curl -sS --retry 3 -H "Authorization: Bearer $GH_TOKEN" -H "X-GitHub-Api-Version: 2022-11-28" "$@"
}

if [ -s "$estado/fijada" ]; then
    tag=$(cat "$estado/fijada")
    [ "$tag" = "$actual" ] && exit 0
    url=https://api.github.com/repos/$repo/releases/tags/$tag
    etag=
    rm -f "$dir/etag"
else
    url=https://api.github.com/repos/$repo/releases/latest
    etag=$(cat "$dir/etag" 2>/dev/null || true)
fi
codigo=$(api -o "$work/release.json" -D "$work/cabeceras" -w '%{http_code}' -H "If-None-Match: $etag" "$url")
[ "$codigo" = 304 ] && exit 0
[ "$codigo" = 200 ] || { echo "GitHub responde $codigo a $url" >&2; exit 1; }
tag=$(jq -er .tag_name "$work/release.json")
guardar_etag() {
    [ -s "$estado/fijada" ] || sed -n 's/^etag: *\(.*\)\r$/\1/Ip' "$work/cabeceras" > "$dir/etag"
}
if [ "$tag" = "$actual" ] || [ "$tag" = "$(cat "$dir/rechazada" 2>/dev/null || true)" ]; then
    guardar_etag
    exit 0
fi

for name in servidor manifest.json; do
    asset=$(jq -er --arg name "$name" '.assets[] | select(.name == $name) | .url' "$work/release.json")
    api -f -L -H "Accept: application/octet-stream" -o "$work/$name" "$asset"
done
[ "$(jq -r .tag "$work/manifest.json")" = "$tag" ]
echo "$(jq -er .sha256.servidor "$work/manifest.json")  $work/servidor" | sha256sum -c --quiet
gh attestation verify "$work/servidor" --repo "$repo" --signer-workflow "$repo/.github/workflows/ci.yml" --source-ref refs/heads/main >/dev/null

install -d "$dir/$tag"
install -m 755 "$work/servidor" "$dir/$tag/servidor"
install -m 644 "$work/manifest.json" "$dir/$tag/manifest.json"

apuntar() {
    ln -sfn "$1" "$dir/.actual"
    mv -T "$dir/.actual" "$dir/actual"
    systemctl reset-failed estudio.service || true
    systemctl restart estudio.service
}
sano() {
    for _ in $(seq 20); do
        curl -fsS -o /dev/null --max-time 2 http://127.0.0.1:8602/salud && return 0
        sleep 1
    done
    return 1
}

apuntar "$tag"
if ! sano; then
    echo "$tag" > "$dir/rechazada"
    [ -n "$actual" ] && apuntar "$actual"
    /usr/local/sbin/estudio-aviso "examenes: $tag no responde en /salud, vuelvo a ${actual:-ninguna release}"
    exit 1
fi
guardar_etag
echo "estudio $tag instalado"

(cd "$dir" && ls -1d v*/ | tr -d / | sort -V | head -n -3 | { grep -vxF "$tag" || true; } | xargs -r rm -rf --)
