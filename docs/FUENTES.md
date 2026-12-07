# Las fuentes

## Las páginas de un PDF

`banco paginas <materia>` saca de cada PDF de una materia su texto, con `pdftotext -layout`, y sus imágenes:

- El texto de `<materia>/pdfs/<nombre>.pdf` está en `<materia>/texto/<nombre>.txt`. Un form feed (`\f`) separa las páginas: la página N es el trozo N.
- La imagen de la página N está en `<materia>/paginas/<nombre>-N.webp`. Un diagrama o una tabla se leen en la imagen, porque el texto los pierde.

## La página de una idea

La `fuente` de un concepto es la página que explica la idea, y no una página que solo la nombra. Su número es la página del PDF, y no el número de la diapositiva.

- Una sigla cita la primera página que la explica.
- Una idea marcada en el `README.md` de la materia que ningún PDF trae cita la página que más se acerca.
