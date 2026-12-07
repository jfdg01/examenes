# ¿Cómo conviven varias materias en un origen?

El servidor sirve cada materia en `/<carpeta>/`, y la raíz lista las materias ([#40](https://github.com/jfdg01/examenes/issues/40), [`f341a04`](https://github.com/jfdg01/examenes/commit/f341a041c3462a38f0d91e8a836bd5b01a4d329c)). El navegador da un solo `localStorage` a todo un origen. ¿Cómo se separan los datos de cada materia, en la ruta del servidor y en `localStorage`?

La respuesta: todas las materias comparten un origen, y la carpeta de la materia va en la ruta y en cada clave.

## Las decisiones

- **La interfaz saca la carpeta de `location.pathname`.** La página vive en `/<carpeta>/`, y una ruta relativa (`api/inicio`) llega al API de su materia. Ninguna ruta del API lleva la carpeta escrita.
- **Cada clave de `localStorage` empieza por la carpeta**, como `<carpeta>-ronda` ([`c3a6f52`](https://github.com/jfdg01/examenes/commit/c3a6f5285e25db4a55fc67758752ab413a151fed)). Sin ese prefijo, la ronda a medias, las respuestas pendientes y el objetivo de una materia pisarían los de otro.
- **El cronómetro de pausas y el plegado de los temas no llevan la carpeta.** Son del estudiante, y no de una materia.

## Las alternativas

- **Un origen por materia** (un puerto o un subdominio cada uno). Aísla el `localStorage`, pero cada materia pide su servidor o su ruta de proxy, y la lista de materias enlaza entre orígenes.
- **Una ruta absoluta `/<carpeta>/api/...`.** La interfaz repite la carpeta en cada `fetch`, y un olvido llama a la materia equivocada.
