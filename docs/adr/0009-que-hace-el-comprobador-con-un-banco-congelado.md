# ¿Qué hace el comprobador con un banco congelado?

El comprobador exige 3 preguntas por concepto ([`7c0e790`](https://github.com/jfdg01/examenes/commit/7c0e790aba83d565ac80ab6c3ba0e50e471e5022)). Un banco que se escribió antes de la regla no la cumple, y reescribirlo cuesta un banco entero ([`d6da7ac`](https://github.com/jfdg01/examenes/commit/d6da7acd3b940201cfc547ba944d33e07d9b8339)). ¿Qué hace el comprobador con un banco congelado que no cumple la cuenta de 3 preguntas por concepto?

La respuesta: avisa, y no falla.

## Las decisiones

- **`congelado` en `materia.json` marca un banco anterior a la regla.** El banco no se reescribe.
- **`banco comprobar` da la cuenta de un banco congelado como aviso.** `banco comprobar` y `servidor comprobar` no fallan por ella ([`2d9eb76`](https://github.com/jfdg01/examenes/commit/2d9eb76ca40591fbf387463ed00b16104513289f)). Un banco que no está congelado falla con la misma cuenta.
- **El aviso se queda.** Dice qué le falta al banco, y quien lo reabra lo ve.

## Las alternativas

- **Reescribir los bancos viejos.** Cuesta un lote entero por materia, y una materia ya cerrada no lo necesita.
- **Quitar la regla de los bancos viejos.** El comprobador deja de ver una cuenta que sí importa, y nada distingue un banco viejo de uno nuevo que se quedó corto.
- **Un error, con el pre-commit en rojo.** Cada edición del banco viejo pide arreglar una cuenta que no se va a arreglar.
