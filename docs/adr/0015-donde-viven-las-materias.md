# ¿Dónde viven las materias?

La app sirve a 3 estudiantes sin conocimientos técnicos, en Linux, macOS con iPhone y Windows con Android. Ninguno abre una terminal. Las materias de derecho traen cientos de páginas escaneadas, y `/lote` cambia los bancos varias veces al día: 17 commits en 5 días ([#77](https://github.com/jfdg01/examenes/issues/77)). El repo es público, y los apuntes son material de terceros. ¿Dónde viven las materias y los historiales, y dónde corre la app que los sirve?

La respuesta: todo vive en `garaserver`, fuera de git, en una carpeta por estudiante y materia, y la app es una web.

## Las decisiones

- **La app es una web en `garaserver`, en `estudio.dibogomez.com`.** El navegador es lo único común a las 5 plataformas. Una app nativa pide 4 builds, y la de iOS una cuenta de Apple de pago.
- **Las materias y los historiales salen de git.** Un commit por cada edición de un estudiante es un coste que nadie paga, y el material de terceros no entra en un repo público. El código sigue en este repo.
- **Cada materia vive en `estudiantes/<estudiante>/<materia>/`, con todo dentro**: el formato, el banco, las páginas, los PDFs y el historial. Una materia es de un solo estudiante, así que copiarla o borrarla es mover una carpeta.
- **Los PDFs viven también en `garaserver`.** Un estudiante abre su materia desde cualquier dispositivo sin descargar nada.
- **La copia de seguridad sustituye a GitHub.** `garaserver` tiene la única copia, y `restic` la lleva cada día a 2 máquinas.

## Las alternativas

- **La app vive en el móvil** ([#69](https://github.com/jfdg01/examenes/issues/69)). El ordenador se conecta al móvil por la red local, con Local Network Access de Chromium, y Safari lo bloquea: el estudiante con iPhone y Mac se queda fuera.
- **El contenido en git, y `garaserver` hace `git pull`** ([#59](https://github.com/jfdg01/examenes/issues/59)). Cada edición en la app choca con el clon, o pide un commit.
- **Un repo privado de contenido.** Las ediciones siguen pidiendo commits.
- **Syncthing entre el PC y `garaserver`.** Una edición simultánea deja archivos `.sync-conflict` que nadie mira.
- **Cada dispositivo guarda una copia, y `garaserver` sincroniza, como Anki.** Pide resolver conflictos en cada dispositivo. Abrir la app sin red queda para [#79](https://github.com/jfdg01/examenes/issues/79).
