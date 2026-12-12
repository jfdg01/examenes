# ¿Quién comprueba el banco, y cuándo?

Un banco cambia por 2 caminos. Un agente lo edita en el PC con `Edit` y `Write`, y el cambio llega a git. Un estudiante edita una pregunta desde la pantalla, y el servidor escribe en `garaserver`, que tiene la única copia de cada materia y la sirve a varios estudiantes ([#91](https://github.com/jfdg01/examenes/issues/91)). Un fallo de `banco comprobar` cuesta menos cuando el agente lo ve en el turno en que lo causa ([`4cf2f3e`](https://github.com/jfdg01/examenes/commit/4cf2f3ece2f3973843aa625d481757b951128697)). ¿Quién comprueba el banco en cada camino, en qué momento, y qué hace con un fallo?

La respuesta: en el PC, el hook de Claude comprueba el banco tras cada edición y avisa sin deshacer, y el pre-commit es el control final. En `garaserver`, el servidor comprueba el banco entero antes de cada escritura y bloquea un error, y `servidor comprobar` recorre cada materia tras cada arranque ([`e61a1cf`](https://github.com/jfdg01/examenes/commit/e61a1cf6103c39ba112a66193d2b45576db7de7c)).

## Las decisiones

- **El hook `PostToolUse` corre `banco comprobar` tras editar un `preguntas`, `conceptos`, `desarrollo` o `materia.json`.** El informe vuelve a Claude con el código 2, y Claude arregla el banco en el turno siguiente.
- **El hook avisa y no deshace la edición.** Un lote deja el banco a medias entre un apartado y otro, y un estado intermedio puede avisar.
- **El pre-commit es el control final** ([`6c0b4c8`](https://github.com/jfdg01/examenes/commit/6c0b4c86ec25760d6c02205082c33f80dbe5e2dd)). Un commit con un banco que falla no entra.
- **El servidor comprueba el banco entero como quedaría, y un error bloquea la escritura con `422`.** Una edición de la pantalla toca una sola pregunta y no pasa por un estado intermedio. Una escritura rota llega a cada estudiante de la materia, sin hook ni pre-commit detrás, y sin un agente que la arregle en el turno siguiente.
- **Un aviso no bloquea la escritura, y la pantalla no lo muestra.** Los bancos congelados del ADR 0009 avisan en cada guardado, y el estudiante no puede arreglarlos desde la pantalla.
- **`servidor comprobar` corre tras cada arranque de `estudio.service`, sin temporizador.** Un banco de `garaserver` cambia solo por el servidor, que ya lo comprueba, o con un despliegue, que reinicia el servicio. Un error avisa por ntfy, y un aviso no.
- **Una materia con errores se sigue sirviendo.** Un error de cuentas no deja a un estudiante sin estudiar.

## Las alternativas

- **Solo el pre-commit.** El fallo llega al final de un lote, lejos de la edición que lo causó.
- **Un hook que bloquea la edición** (`PreToolUse`). Un lote en varios archivos no puede pasar por un estado intermedio.
- **Una skill que pide correr el comprobador.** El agente la olvida, y un hook corre siempre.
- **Un servidor que avisa y escribe.** El banco roto queda en la única copia, y nadie lo ve hasta el siguiente arranque.
- **Un servidor que comprueba solo la pregunta editada.** Necesita un segundo juego de reglas fuera de `banco`, y `el-conector-mcp` ([#85](https://github.com/jfdg01/examenes/issues/85)) escribe apartados enteros, con reglas que cruzan preguntas. El precio del banco entero: un error previo en otra pregunta bloquea cada edición de la materia.
