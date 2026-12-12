#!/bin/bash
salida=$(/var/lib/estudio/releases/actual/servidor comprobar /var/lib/estudio/estudiantes) && { echo "$salida"; exit 0; }
echo "$salida"
/usr/local/sbin/estudio-aviso "examenes: $(echo "$salida" | tail -n 1)"
exit 1
