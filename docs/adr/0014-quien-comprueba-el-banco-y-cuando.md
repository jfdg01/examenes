# ¿Quién comprueba el banco, y cuándo?

Un agente edita los bancos con `Edit` y `Write`. Un fallo de `banco comprobar` cuesta menos cuando el agente lo ve en el turno en que lo causa ([`4cf2f3e`](https://github.com/jfdg01/examenes/commit/4cf2f3ece2f3973843aa625d481757b951128697)). ¿Quién comprueba el banco, en qué momento, y qué hace con un fallo?

La respuesta: el hook de Claude comprueba el banco tras cada edición y avisa sin deshacer, y el pre-commit es el control final.

## Las decisiones

- **El hook `PostToolUse` corre `banco comprobar` tras editar un `preguntas`, `conceptos`, `desarrollo` o `materia.json`.** El informe vuelve a Claude con el código 2, y Claude arregla el banco en el turno siguiente.
- **El hook avisa y no deshace la edición.** Un lote deja el banco a medias entre un apartado y otro, y un estado intermedio puede avisar.
- **El pre-commit es el control final** ([`6c0b4c8`](https://github.com/jfdg01/examenes/commit/6c0b4c86ec25760d6c02205082c33f80dbe5e2dd)). Un commit con un banco que falla no entra.

## Las alternativas

- **Solo el pre-commit.** El fallo llega al final de un lote, lejos de la edición que lo causó.
- **Un hook que bloquea la edición** (`PreToolUse`). Un lote en varios archivos no puede pasar por un estado intermedio.
- **Una skill que pide correr el comprobador.** El agente la olvida, y un hook corre siempre.
