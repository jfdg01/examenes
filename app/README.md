# La app de práctica

Un servidor de Rust y una interfaz de Svelte 5. Las decisiones del stack están en [el ADR 0001](../docs/adr/0001-en-que-lenguajes-va-la-app.md), y dónde corre la lógica está en [el ADR 0002](../docs/adr/0002-donde-corre-la-logica-de-la-app.md).

- `nucleo/`: toda la lógica, sin leer archivos ni la red. Corre en el navegador como WASM, y el servidor usa sus tipos para validar.
- `servidor/`: el servidor de `axum`. Guarda y sirve los archivos de cada materia, con gzip.
- `banco/`: las herramientas del banco de una materia, para su dueño: `banco comprobar`, `banco importar`, `banco montar`, `banco paginas`, `banco preparar` y `banco revision`, con las reglas de [`CONCEPTOS.md`](../docs/CONCEPTOS.md), [`TEST.md`](../docs/TEST.md), [`DESARROLLO.md`](../docs/DESARROLLO.md) y [`FUENTES.md`](../docs/FUENTES.md). `comprobar` necesita `pdfinfo`, de poppler. `paginas` necesita `pdfinfo`, `pdftoppm` y `pdftotext`, de poppler, y `ffmpeg`, con `libwebp`.
- `interfaz/`: la interfaz de Svelte 5, con Vite, TypeScript y Tailwind 4. `main.ts` monta `Lista.svelte` en `/`, `Plan.svelte` en `/?plan` y `App.svelte` en `/<carpeta>/`. Cada pantalla lleva en su línea de arriba `Pomodoro.svelte`, el botón del cronómetro de pausas, menos en un simulacro.

## Arrancar

Los comandos de la instalación y del arranque están en [el README de la raíz](../README.md).

El servidor recibe la raíz de los estudiantes, su dirección y la identidad. `--estudiante <nombre>` sirve a un estudiante fijo, para el PC. `--equipo` y `--aud` validan el JWT de Cloudflare Access, por [el ADR 0016](../docs/adr/0016-como-entra-un-estudiante.md), y leen `<raiz>/estudiantes.toml`, con la forma de `servidor/estudiantes.ejemplo.toml`. Cada carpeta de `<raiz>/<estudiante>/` con `materia.json` es una materia en `/<carpeta>/`. El servidor lee la raíz en cada petición, así que una materia nueva aparece sin reiniciar.

`npm run build` corre antes `npm run wasm`, que deja el módulo de `nucleo` y sus tipos de `tsify` en `interfaz/src/nucleo/`, fuera de git. Un cambio de un tipo en Rust rompe la build de la interfaz.

## Los tests

`cargo test` corre los tests de `nucleo`, del servidor y de `banco`. Cada test del servidor crea una raíz temporal de estudiantes y le habla por HTTP.

El hook `.githooks/pre-commit` prueba una copia del stage: corre `cargo test` en un commit que cambia `app/`, `npm run build` en uno que cambia `interfaz/`, `servidor/` o `nucleo/`, y `banco comprobar` en uno que cambia el banco de una materia. El hook `.githooks/pre-push` corre `npm run comprobar` sobre una copia de cada commit que se sube y cambia esas 3 carpetas. Un clon nuevo los activa con `git config core.hooksPath .githooks`.

`npm run comprobar` construye el servidor y la interfaz, y corre en Playwright cada pantalla en el ancho del móvil y en el del PC, contra una copia de la materia de `interfaz/prueba/`, que sale del banco de LN y lleva un `conceptos.json` de prueba. Las capturas quedan en `interfaz/capturas/`, fuera de git. Las clases sin estilo, como `materia`, `opcion` o `tirador`, existen para las aserciones de la comprobación: no las borres.
