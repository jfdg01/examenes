#!/bin/sh
# ADR-0014
ruta=$(jq -r '.tool_input.file_path // empty')
ruta=${ruta#"$CLAUDE_PROJECT_DIR"/}
examen=$(printf '%s\n' "$ruta" | sed -nE 's#^(materias/[^/]+)/(preguntas|conceptos|desarrollo|examen)\.json$#\1#p')
[ -n "$examen" ] || exit 0
cd "$CLAUDE_PROJECT_DIR" || exit 0
informe=$(cargo run -q --manifest-path app/Cargo.toml -p banco -- comprobar "$examen" 2>&1) && exit 0
printf 'banco comprobar %s falla:\n%s\n' "$examen" "$informe" >&2
exit 2
