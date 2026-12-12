# Exámenes

Una app para preparar exámenes tipo test de la universidad. Cada pregunta sale de una diapositiva del temario, y la solución enseña esa página y explica cada opción. La app reparte las preguntas en sesiones de 12 y vuelve a las falladas y a las vencidas hasta que las sabes.

![El inicio de ASN: el progreso, la nota esperada y los temas](docs/capturas/pc-inicio.webp)

![La solución en el PC, con la explicación y la diapositiva](docs/capturas/pc-solucion.webp)

<img src="docs/capturas/movil-solucion.webp" alt="La solución en el móvil" width="300">

El vocabulario de la app está en [`GLOSSARY.md`](GLOSSARY.md).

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
cd .. && cargo run --release -p servidor -- ../estudiantes-prueba 127.0.0.1:8602 --estudiante gara
```

Abre `http://127.0.0.1:8602/prueba/`. Tus respuestas y tus notas se guardan en la carpeta de cada materia, fuera de git.

El código, los tests y el hook de git están en [`app/README.md`](app/README.md).
