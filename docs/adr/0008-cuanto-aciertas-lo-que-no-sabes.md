# ¿Cuánto aciertas lo que no sabes?

La tarjeta de la nota da la probabilidad de sacar una nota o más el día del examen ([#36](https://github.com/jfdg01/examenes/issues/36)). Una pregunta que no sabes puede salir bien, y una que sabes hoy puede estar olvidada ese día. ¿Con qué probabilidad acierta el estudiante cada pregunta del examen: una vista, una fallada y una sin ver?

La respuesta: la probabilidad de FSRS ese día para lo visto, y el azar para lo fallado y lo no visto.

## Las decisiones

- **Una pregunta vista acierta con su probabilidad de FSRS el día del examen.** Es la misma medida que ordena la sesión, como dice [el ADR 0004](0004-que-planificador-usa-la-app.md). Sin fecha, o con la fecha pasada, el día es hoy.
- **Una fallada acierta al azar hasta que la aciertas.** FSRS da un 100 % justo después de un fallo, porque acabas de leer la solución. Con ese número, fallar subiría la nota.
- **Una pregunta sin ver acierta al azar, con `1 / opciones`.** Ninguna otra pregunta de test baja de ese número.
- **Una pregunta queda en blanco cuando contestarla resta de media.** Depende de su probabilidad y de la penalización del examen.
- **Una pregunta de desarrollo sin ver o fallada vale 0.** Un texto no se acierta al azar.
- **Las preguntas que ganas en las próximas sesiones aciertan como las que ya sabes.** El ritmo ya descuenta lo que olvidas, porque compara lo que sabes con lo que sabías.

## Las alternativas

- **Lo que sabes acierta siempre, y lo vencido con tu porcentaje en las vencidas.** No ve la diferencia entre una pregunta al 91 % y otra al 100 %, ni lo que olvidas hasta el examen.
- **Una meta de preguntas para un 95 %.** Con probabilidades reales, el 95 % de sacar un 10 no llega con ningún número de preguntas.
- **Un porcentaje global de aciertos.** Mezcla los aciertos de preguntas que sí sabes, y sube la probabilidad.
- **Una constante fija, como 0,5.** No sigue a un examen de 3 opciones ni a un examen de 4.
