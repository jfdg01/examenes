# ¿Cuánto aciertas lo que no sabes?

La tarjeta de la nota da la probabilidad de sacar una nota o más ([`5bf5bb1`](https://github.com/jfdg01/examenes/commit/5bf5bb18ff287b5913ef75bc835236dbc3167471)). Una pregunta que no sabes puede salir bien: la probabilidad necesita un número para eso ([`4dabc9a`](https://github.com/jfdg01/examenes/commit/4dabc9a28c6e0f3bd3f0f2b3d0e128e89fe756e4)). ¿Con qué probabilidad acierta el estudiante una pregunta del examen que no sabe: una pregunta vista y vencida, o una pregunta sin ver?

La respuesta: tu porcentaje con «dudo» en lo visto, y el azar en lo no visto.

## Las decisiones

- **Una pregunta vista que no sabes acierta con tu porcentaje de aciertos con «dudo».** Tu historial mide cuánto vale tu duda, sin un número fijo.
- **Una pregunta sin ver acierta a ciegas, con `1 / opciones`.** Sin historial de esa pregunta, el azar es lo único que se sabe.
- **Un historial sin dudas usa también el azar.** Con 0 dudas no hay porcentaje.
- **La tasa de cada grupo pesa por el tamaño del grupo.** La media de las preguntas que no sabes y las no vistas es la tasa de acertar una duda.

## Las alternativas

- **Un porcentaje global de aciertos.** Mezcla los aciertos con «seguro», que son de preguntas que sí sabes, y sube la probabilidad de una duda.
- **El azar para todo lo que no sabes.** Tira lo que el historial dice de ti, y la meta sale más lejos de lo que es.
- **Una constante fija, como 0,5.** No sigue a un examen de 3 opciones ni a un examen de 4.
