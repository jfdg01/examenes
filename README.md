# Exámenes

Una app para preparar exámenes tipo test de la universidad. Cada pregunta sale de una diapositiva del temario, y la solución enseña esa página y explica cada opción. La app reparte las preguntas en sesiones de 12 y vuelve a las falladas y a las vencidas hasta que las sabes.

![El inicio de ASN: el progreso, la nota esperada y los temas](docs/capturas/pc-inicio.webp)

![La solución en el PC, con la explicación y la diapositiva](docs/capturas/pc-solucion.webp)

<img src="docs/capturas/movil-solucion.webp" alt="La solución en el móvil" width="300">

Cada carpeta de `estudiantes/<estudiante>/` es una materia del estudiante, con su banco de preguntas y las páginas del temario. Los PDFs de `estudiantes/gara/asn/` y `estudiantes/gara/ps/` están en git, y la app los abre en la página de cada pregunta. El vocabulario de la app está en [`GLOSSARY.md`](GLOSSARY.md).

## Instalar

Necesitas [Rust](https://rustup.rs) y Node 22 o más nuevo, con `npm`. `instalar.sh` instala el resto, y dice qué falta del sistema para crear una materia.

```bash
git clone https://github.com/jfdg01/examenes.git
cd examenes
./instalar.sh
```

## Arrancar

```bash
cd app/interfaz && npm run build
cd .. && cargo run --release -p servidor -- ../estudiantes 127.0.0.1:8602 --estudiante gara
```

Abre `http://127.0.0.1:8602` y elige una materia. Tus respuestas y tus notas se guardan en la carpeta de cada materia, fuera de git.

Para abrir la app desde el móvil, publícala en tu tailnet con `tailscale serve --bg --https=8601 http://127.0.0.1:8602`.

## Crear una materia nueva

Un agente de código, como Claude Code, escribe primero los conceptos, con las reglas de [`docs/CONCEPTOS.md`](docs/CONCEPTOS.md), y después las preguntas de test, con las de [`docs/TEST.md`](docs/TEST.md), y las de desarrollo, con las de [`docs/DESARROLLO.md`](docs/DESARROLLO.md). La skill de proyecto `lote` lanza un agente creador y un agente revisor por apartado, en paralelo. Antes, prepara la carpeta de la materia. Los comandos necesitan `poppler` y `ffmpeg`.

1. Crea una carpeta en `estudiantes/gara/`, como `estudiantes/gara/redes/`, y pon los PDFs del temario en `estudiantes/gara/redes/pdfs/`.
2. Copia `estudiantes/gara/ps/materia.json` a `estudiantes/gara/redes/materia.json`, y cambia el título, el examen, los PDFs y sus apartados.
3. Crea `estudiantes/gara/redes/preguntas.json` con una lista vacía: `[]`.
4. Saca el texto y las imágenes de cada página:

```bash
cargo run --manifest-path app/Cargo.toml -p banco -- paginas estudiantes/gara/redes
```

5. Pide al agente `/lote estudiantes/gara/redes conceptos`, y después `/lote estudiantes/gara/redes test`.

> [!WARNING]
> Una materia entera gasta muchos tokens. Cada apartado lanza un creador y un revisor, y cada uno lee todas las páginas de su PDF, también las imágenes. Empieza con un solo apartado para ver el gasto.

La materia aparece en la lista de la app sin reiniciar el servidor.

El código, los tests y el hook de git están en [`app/README.md`](app/README.md).
