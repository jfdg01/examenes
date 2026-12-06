# ¿Qué dice el botón de no contestar?

La sesión de test lleva el botón en blanco, como el simulacro ([`6a2de85`](https://github.com/jfdg01/examenes/commit/6a2de85c4fd356904d21b29ff41de0224593106a)). Las 2 pantallas ejecutan la misma acción, `oncontestar(null, false)`, pero la regla de cada una es distinta. ¿Qué texto lleva el botón de no contestar en cada pantalla?

La respuesta: «No la sé» en la sesión y «En blanco» en el simulacro.

## Las decisiones

- **En la sesión el botón dice «No la sé».** Una pregunta en blanco entra en FSRS como Again, y «En blanco» parece una respuesta que no puntúa ([`9abced0`](https://github.com/jfdg01/examenes/commit/9abced0c5540bb0cb86681576a90a1da208f584d)).
- **En el simulacro el botón dice «En blanco».** Es la regla del examen: un blanco ni suma ni resta.
- **La ayuda de la pregunta nombra el botón por su texto de la pantalla.**

## Las alternativas

- **«En blanco» en las 2 pantallas.** En la sesión, el estudiante deja de contestar lo que no sabe, porque cree que no cuesta nada.
- **«No la sé» en las 2 pantallas.** El simulacro pierde el nombre de la regla del examen.
- **2 botones distintos.** Duplica el componente por un texto.
