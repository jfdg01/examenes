. "$(dirname "${BASH_SOURCE[0]}")/versiones"

case $(uname -m) in
x86_64) arq=amd64 ;;
aarch64) arq=arm64 ;;
esac

descargar() {
    local sha=${1}_$(uname -m)
    curl -fsSL -o "$2" "$3"
    echo "${!sha}  $2" | sha256sum -c --quiet
}

instalar_restic() {
    local work
    if [ "$(restic version 2>/dev/null | cut -d' ' -f2)" = "$RESTIC" ]; then
        return
    fi
    work=$(mktemp -d)
    descargar RESTIC "$work/restic.bz2" "https://github.com/restic/restic/releases/download/v$RESTIC/restic_${RESTIC}_linux_$arq.bz2"
    bunzip2 "$work/restic.bz2"
    install -m 755 "$work/restic" /usr/local/bin/restic
    rm -rf "$work"
}

instalar_rest_server() {
    local work
    if [ "$(rest-server --version 2>/dev/null | cut -d' ' -f4)" = "$REST_SERVER" ]; then
        return
    fi
    work=$(mktemp -d)
    descargar REST_SERVER "$work/rest-server.tar.gz" "https://github.com/restic/rest-server/releases/download/v$REST_SERVER/rest-server_${REST_SERVER}_linux_$arq.tar.gz"
    tar -xzf "$work/rest-server.tar.gz" -C "$work" --strip-components=1
    install -m 755 "$work/rest-server" /usr/local/bin/rest-server
    rm -rf "$work"
}
