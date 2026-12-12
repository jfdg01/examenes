raiz=$(git rev-parse --show-toplevel)
copias=$(mktemp -d)
trap 'rm -rf "$copias"' EXIT
trap 'exit 1' INT TERM
mkdir -p "$raiz/app/target/copia"

enlazar() {
  ln -s "$raiz/app/target/copia" "$1/app/target"
  ln -s "$raiz/app/interfaz/node_modules" "$1/app/interfaz/node_modules"
}

copiar_index() {
  git checkout-index --all --prefix="$1/"
  enlazar "$1"
}

copiar_commit() {
  GIT_INDEX_FILE="$copias/index" git read-tree "$2"
  GIT_INDEX_FILE="$copias/index" git checkout-index --all --prefix="$1/"
  enlazar "$1"
}
