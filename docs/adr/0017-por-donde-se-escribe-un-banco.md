# ¿Por dónde se escribe un banco?

Los bancos viven en `garaserver`, fuera de git ([ADR 0015](0015-donde-viven-las-materias.md)). Los estudiantes no técnicos generan sus preguntas con la app normal de Claude, en web, escritorio o móvil, con su propia cuenta. El dueño genera con `/lote` en Claude Code. Un banco roto rompe el repaso del estudiante, y nadie lo ve hasta que estudia ([#77](https://github.com/jfdg01/examenes/issues/77)). ¿Por qué camino llega una escritura al banco, y quién la comprueba?

La respuesta: toda escritura va por el conector MCP de `servidor`, también la de `/lote`, y `servidor` comprueba cada lote antes de guardarlo.

## Las decisiones

- **El conector MCP vive en `servidor`, en `/mcp`**, con `rmcp` ([#85](https://github.com/jfdg01/examenes/issues/85)). Es el único camino de escritura, así que la comprobación vive en un solo sitio.
- **Las herramientas escriben por lotes.** `servidor` comprueba el lote con la lógica de `banco`, y un lote con un fallo no entra. El fallo vuelve a Claude, que lo corrige.
- **Una escritura no pisa una edición posterior a su lectura.** El estudiante puede editar una pregunta en la web mientras Claude genera.
- **`servidor` guarda un registro de solo añadir con cada edición**, y el banco anterior a cada escritura. Un lote malo se deshace sin git.
- **La guía de escritura vive en las instrucciones del conector**, y no en una skill. Una skill propia no llega con certeza a la app del móvil, y las instrucciones llegan a cada cliente.
- **`/lote` escribe también por el conector** ([#87](https://github.com/jfdg01/examenes/issues/87)). El hook y el pre-commit de [ADR 0014](0014-quien-comprueba-el-banco-y-cuando.md) ([4cf2f3e](https://github.com/jfdg01/examenes/commit/4cf2f3e)) dejan de ver los bancos, que ya no están en el repo.

## Las alternativas

- **`banco bajar` y `banco subir`.** Pide una terminal, y los amigos no la usan.
- **rsync o SSHFS a `garaserver`.** Pide una terminal y una cuenta SSH por estudiante, y salta la comprobación.
- **`/lote` en `garaserver` por SSH.** Sirve solo al dueño, y deja dos caminos de escritura.
- **Un servidor de generación con una clave de API propia.** El dueño paga la generación de todos, y la app duplica lo que Claude ya hace.
- **Una skill con la guía.** No llega con certeza al móvil, y no comprueba nada.
