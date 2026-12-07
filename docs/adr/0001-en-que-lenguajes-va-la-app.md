# ¿En qué lenguajes va la app?

La app de práctica es un servidor de Rust y una interfaz de Svelte 5. El código vive en `app/`. El objetivo es una app robusta, con un código fácil de leer y fácil de escalar a más materias. Dónde corre la lógica, y el formato de `respuestas.jsonl`, están en [el ADR 0002](0002-donde-corre-la-logica-de-la-app.md). ¿En qué lenguaje y con qué framework va cada parte?

La respuesta: el servidor va en Rust, y la interfaz en Svelte 5.

## Las decisiones

- **La lógica vive en Rust.** Un crate `nucleo` tiene toda la lógica: el estado de las preguntas, la sesión, el simulacro y la tarjeta de la nota. `nucleo` no lee archivos ni la red, y sus tests corren con `cargo test`.
- **La interfaz es Svelte 5 con Vite, sin SvelteKit.** La interfaz tiene una sola página. Vite compila Svelte a archivos estáticos en `dist/`, y el servidor de Rust los sirve.
- **Los componentes van en TypeScript.** `App.svelte` guarda el estado de la ronda y llama a `nucleo`. Cada componente recibe sus datos por props y avisa con callbacks.
- **El estilo va en Tailwind 4**, con `@tailwindcss/vite` y su preflight. `app.css` lleva solo los imports, el `@theme` y las `@font-face`: la paleta Gruvbox, la fuente JetBrains Mono de `src/fuentes/` y el breakpoint propio `pc:`, en 900 px, que corta el móvil y el PC.
- **El servidor usa `axum`**, con `tokio` y `tower-http`.
- **Un solo proceso sirve todas las materias.** Cada materia tiene su ruta: `/ln/`, `/asn/` y `/ps/`. Una materia nueva es solo una carpeta nueva, sin un puerto nuevo ni una ruta nueva de `tailscale serve`. Todas las materias comparten un origen, así que cada clave de `localStorage` lleva el nombre de la materia.
- **Las herramientas del banco también van en Rust.** El proyecto no tiene Python.

## Las alternativas

- **La lógica en TypeScript**, con Rust solo para guardar los archivos. El dueño no quiere mantener la lógica en JavaScript ni en TypeScript.
- **SvelteKit con `adapter-static`.** Da el mismo resultado que Vite, con rutas y configuración que una sola página no usa.
- **Un bloque `<style>` por componente.** Cada componente repite los colores y el corte de 900 px, y la media query del PC queda lejos de la clase a la que cambia.
- **Un proceso por materia**, con un puerto por materia. Cada materia nueva necesita un puerto libre y una ruta de `tailscale serve`.
