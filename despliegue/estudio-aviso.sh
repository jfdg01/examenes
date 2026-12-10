#!/bin/bash
echo "$1"
curl -fsS --max-time 10 -H "Tags: examenes" -d "$1" "$AVISOS" || echo "La cola de avisos no recibe el aviso" >&2
exit 0
