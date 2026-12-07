# ¿Qué tipo tiene la página de `sin_pregunta`?

`sin_pregunta` guarda, para cada PDF, las páginas que no llevan pregunta y la razón de cada una. En JSON, la clave de un objeto es siempre una cadena. ¿La página va como número o como texto?

La respuesta: como texto, como cada clave de un objeto de JSON.

## Las decisiones

- **La clave es la página como texto, `"1"`, y el tipo de Rust es `BTreeMap<String, String>`.** El WASM de `nucleo` no convierte `"1"` en un `u32`: la interfaz de ASN y la de PS se quedaban vacías ([`92eaabf`](https://github.com/jfdg01/examenes/commit/92eaabf3e2821559a89972be7bd2a3e7e503ba4c)).
- **`banco comprobar` pasa cada página a texto para buscarla.** La comparación con las páginas de los conceptos va en un solo sitio.

## Las alternativas

- **`BTreeMap<u32, String>`.** `serde_json` lo lee en nativo, pero falla en el WASM del navegador, que es donde corre la interfaz.
- **Una lista de `{pagina, razon}`.** Cambia el formato de cada `materia.json` por un fallo que el texto evita.
