# ¿Dónde nace el audio del Pomodoro?

Al acabar una fase suenan 3 notas ([`321bcd7`](https://github.com/jfdg01/examenes/commit/321bcd7cede0ad02efffb01b53a145d2ad79e424)). El cronómetro vive arriba en cada pantalla, y cada pantalla monta su propio componente. ¿Dónde nace el audio de las 3 notas, y dónde vive?

La respuesta: nace en el clic de arrancar, y vive fuera de cada copia del botón.

## Las decisiones

- **El `AudioContext` se crea en el clic que arranca la fase.** El navegador solo deja sonar tras un gesto del usuario, y el fin de la fase llega sin gesto.
- **El `AudioContext` es una variable del módulo.** Cada pantalla monta su copia del botón, y un contexto por copia se perdería al cambiar de pantalla con la fase en marcha.

## Las alternativas

- **Crear el contexto al acabar la fase.** El navegador lo deja en `suspended` y no suena.
- **Un `<audio>` con un archivo.** Añade un recurso al servidor por 3 notas que un oscilador da.
- **Un estado global fuera del componente.** Un módulo con una variable da lo mismo sin otra capa.
