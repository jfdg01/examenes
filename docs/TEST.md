# Las preguntas de test: `preguntas.json`

Las preguntas de test de una materia son una lista en JSON, en `<materia>/preguntas.json`. Cada una pone a prueba un concepto de [`CONCEPTOS.md`](CONCEPTOS.md). `<materia>` es la carpeta de la materia, como `estudiantes/gara/ps`.

```json
{
  "id": "transporte-007",
  "concepto": "transporte-ssh-clave-de-sesion",
  "apartado": "transporte",
  "pregunta": "En SSH, ¿cómo acuerdan el cliente y el servidor la clave de sesión?",
  "correcta": {
    "texto": "Con un intercambio Diffie-Hellman, firmado por la clave del servidor",
    "explicacion": "Con Diffie-Hellman, los dos calculan la misma clave sin enviarla. La firma del servidor impide que un intermediario se haga pasar por él."
  },
  "distractores": [
    {
      "texto": "El cliente la cifra con la clave pública del servidor",
      "explicacion": "Es el intercambio RSA de TLS 1.2, y no el de SSH."
    },
    {
      "texto": "El servidor la envía firmada con su clave privada",
      "explicacion": "Una firma da autenticidad, y no confidencialidad. La clave viajaría a la vista."
    }
  ]
}
```

- `id` es la clave del historial, y no cambia nunca. Empieza por el `apartado`: `transporte-007`, y `transporte-s03` para una sigla.
- `concepto` es un `id` de `conceptos.json`. La página de la pregunta es la `fuente` de su concepto.
- `apartado` es el de su concepto. En una materia congelada sin `conceptos.json`, es un apartado de un tema de `materia.json`. Su nombre está en el campo `apartados` de `materia.json`, y la cabecera de la pregunta lo muestra.
- `distractores` tiene `opciones` − 1 opciones. La interfaz baraja la correcta con los distractores.

## Las reglas

Las reglas siguen la revisión de Haladyna, Downing y Rodriguez (2002) y la guía de redacción del NBME. Valen para cada banco, salvo los congelados, como ASN y CA, que no se reescriben.

1. **3 preguntas por concepto**, cada una desde un ángulo distinto, lo más ortogonales entre sí que sea razonable. Así, los 3 ángulos cubren la idea entera, y la app repasa cada uno por separado.
2. **Una sola respuesta defendible.** La correcta es cierta según su página, y cada distractor es falso.
3. **El enunciado se contesta sin las opciones.** Con las opciones tapadas, quien sabe la idea da una respuesta corta. El enunciado pide una sola cosa, con el término del temario y con otras palabras que la diapositiva. El enunciado da su contexto: el protocolo, el mecanismo o el proceso del que habla. Quien sabe la idea y no ha visto la diapositiva entiende qué se pregunta. Una palabra con un sentido propio en la diapositiva lleva ese sentido: "el orden" no basta, y "el orden de cifrado y MAC para proteger la integridad" sí. Un ejemplo de la diapositiva sale descrito en el enunciado, con los datos que la respuesta necesita. "El protocolo de ejemplo" no basta. Un ejemplo que no cabe en el enunciado no tiene pregunta: la pregunta va a la idea general. El enunciado no remite al documento: "según el PDF" o "en la diapositiva" no van. Un nombre propio sale entero: "el Gran Cortafuegos chino", y no "el chino".
4. **Cada distractor es un error plausible**, la confusión más probable de quien estudia. Sale del temario, o es una idea plausible fuera de él. Cada distractor falla por un _matiz_ que su explicación nombra.
5. **Ninguna pista fuera de la idea.** Las opciones tienen una longitud y una forma gramatical parecidas. La correcta es la más larga en 1 de cada 3 preguntas de media, y la más corta también: acortar la correcta para callar un aviso cambia una pista por otra. Un término clave, una sigla o una traducción del enunciado sale en todas las opciones o en ninguna. Una palabra común, como "atacante" o "servidor", queda fuera de esta regla. Un "siempre", un "nunca" o un "solo" que hace falso un distractor por exclusión lo delata, y sale también en la correcta. "Un solo" y "una sola" dan un número, y no son un absoluto. Cada opción se lee sola, porque la interfaz las randomiza.
6. **El enunciado es afirmativo**, y pregunta qué es, qué hace o por qué.
7. **Cada opción lleva su explicación.** La de la correcta dice el mecanismo o la razón que la hace cierta, sin repetir el enunciado ni la correcta. La de un distractor nombra su matiz.
8. **Un concepto de sigla tiene una sola pregunta:** el enunciado da la sigla y pide su significado, con 2 desarrollos plausibles como distractores.
9. **El código va en un bloque** entre dos líneas ` ``` `, en el enunciado, en una opción o en una explicación. Una pregunta de qué imprime o de si compila sale de un programa que el creador compila y corre antes, con el `rustc` de `rust-toolchain.toml` si es Rust. Un bloque ocupa varias líneas, y el borrador no lo admite: la pregunta se escribe por el conector o en `preguntas.json`.

Una pregunta que pasa a preguntar otra idea lleva un `id` nuevo. Una pregunta que cambia de forma o de distractores conserva su `id`, como en una edición a mano del JSON.

## El borrador

El creador escribe las preguntas en un borrador en Markdown, y no en el JSON: el borrador cuesta menos tokens que el JSON, y un fallo cae en una sola línea. El borrador tiene un bloque por pregunta, y las 3 preguntas de un concepto repiten su encabezado:

```
## ciclo-de-vida-defensa-en-profundidad
¿Qué significa aplicar defensa en profundidad?
+ Aplicar medidas de seguridad en todo el ciclo | Cada control puede fallar. Con controles en cada fase, el atacante que pasa uno se encuentra con el siguiente.
- Un solo control robusto en el perímetro | Una sola barrera es un único punto de fallo.
- Auditar la seguridad una vez | La seguridad cubre todo el ciclo.
```

- El encabezado da el `concepto`, que ya está en `conceptos.json`.
- La línea sin marca es el enunciado, la línea `+` es la correcta y cada línea `-` es un distractor. Un bloque tiene una sola línea de enunciado, una sola línea `+` y al menos una línea `-`.
- Una opción da su texto y su explicación, separados por un solo `|`. `\|` escribe un `|` literal, y `\\` escribe una `\`.

`banco importar` añade las preguntas del borrador al final de `preguntas.json`. Cada pregunta recibe el siguiente `id` libre del apartado: `ciclo-de-vida-127`, y `ciclo-de-vida-s15` para un concepto de sigla.

```bash
app/target/debug/banco importar estudiantes/gara/ps/trabajo/ciclo-de-vida test ciclo-de-vida tanda.md
```

`importar` solo añade preguntas. Un concepto del borrador que ya tiene preguntas en el banco da un error. `importar` lista todos los errores del borrador de una pasada, cada uno con su línea, y con un error el banco queda igual. Una edición de una pregunta del banco se hace a mano en el JSON.

## El comprobador

`banco comprobar <carpeta>` falla con cada pregunta que rompe el formato: un `id` repetido, un `concepto` que no está en `conceptos.json` o de otro apartado, un apartado sin nombre, un número de distractores distinto de `opciones` − 1, un distractor igual a la correcta, y un `concepto` con 1 pregunta, con 2 o con más de 3. Un `concepto` que empieza por `sigla-` tiene una sola pregunta. Falla también con una opción sin explicación. También avisa, sin fallar, de estas cosas:

- un "siempre", un "nunca" o un "solo" de un distractor que la correcta no dice;
- una correcta que es la opción más larga, o la más corta, en más de 1 de cada 3 preguntas, sin contar las siglas;
- una explicación de la correcta de menos de 8 palabras;
- dos explicaciones de distractores del mismo apartado con el mismo texto;
- una respuesta del historial con un `id` fuera del banco;
- un `concepto` sin preguntas en un apartado que ya tiene preguntas de test, para guardar un apartado por tandas;
- un `concepto` con menos de 3 preguntas o con más de 3, en una materia con `"congelado": true` en `materia.json`. Un banco congelado no sigue esa regla, y no se reescribe.

Un aviso de una pista o de una explicación lo juzga el revisor: un absoluto que no delata al distractor se queda.

## El creador

El creador escribe las preguntas de un apartado en su carpeta de trabajo, `<materia>/trabajo/<apartado>/`. La carpeta tiene una copia de `materia.json` y de `conceptos.json`, su propio `preguntas.json` y un enlace `pdfs` a los PDFs de la materia. Así `banco importar` y `banco comprobar` corren sin tocar el banco de la materia.

1. El creador escribe una tanda de unas 10 preguntas en un borrador de su carpeta. Una tanda lleva conceptos enteros, porque `banco importar` no añade preguntas a un concepto con preguntas.
2. El creador revisa su tanda: compara cada pregunta con la página de su concepto y con las reglas.
3. El creador corre `banco importar` y `banco comprobar` en su carpeta, y arregla los errores y los avisos. Una pregunta ya importada se arregla a mano en el `preguntas.json` de la carpeta.
4. El creador sigue con la siguiente tanda. El apartado acaba cuando cada concepto del apartado tiene sus preguntas, y `banco comprobar` no da ningún error ni aviso de sus preguntas.

El creador no cambia `conceptos.json`. Un concepto que no da 3 preguntas, o una idea sin concepto, va a sus dudas.

Cada archivo del creador vive en su carpeta de trabajo, también los borradores, porque otros creadores escriben otros apartados a la vez. El creador usa el binario `app/target/debug/banco`, y deja `cargo` al agente principal: varios `cargo` a la vez se bloquean.

Al acabar, el creador devuelve en pocas líneas el número de preguntas, cada aviso que dejó a propósito con su razón, y cada duda sobre una regla o un concepto.

## La revisión

Un agente que no escribió las preguntas revisa el apartado entero: compara cada pregunta con la página de su concepto y con las reglas. El revisor acaba cuando juzgó cada pregunta del apartado. Un fallo señala la página o la regla que rompe la pregunta.

El revisor deja el banco como está, y escribe un informe en JSON con una lista de fallos, en `<materia>/trabajo/revision-<apartado>.json`. Al acabar, devuelve en pocas líneas el número de fallos graves y leves, y los 3 fallos más importantes.

```json
{
  "id": "transporte-007",
  "regla": 2,
  "gravedad": "grave",
  "fallo": "El distractor 2 también es cierto según la página 41.",
  "arreglo": { "distractores": [{ "texto": "…", "explicacion": "…" }, { "texto": "…", "explicacion": "…" }] }
}
```

- `id` es la pregunta del fallo, o `null` para un fallo sin pregunta, como un concepto sin preguntas.
- `regla` es el número de la regla rota.
- `gravedad` es `grave` para un fallo de la regla 2, y `leve` para el resto.
- `arreglo` da los campos nuevos de la pregunta, o `null` para un fallo sin arreglo claro. Un arreglo cambia solo `pregunta`, `correcta` y `distractores`. Cada opción da su `texto` y su `explicacion`, que sigue la regla 7.

`banco revision <materia> test <informe>...` aplica los arreglos y lista los fallos sin aplicar con `A mano:`.
