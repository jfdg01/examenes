# ¿Cómo entra un estudiante?

La app y su conector MCP viven en `estudio.dibogomez.com`, abiertos a internet ([ADR 0015](0015-donde-viven-las-materias.md)). Claude llama al conector desde la nube de Anthropic, y el conector pide OAuth. Los estudiantes no son técnicos, y cada uno ve solo sus materias. ¿Cómo prueba un estudiante quién es, en la web y en el conector, y cómo lo sabe `servidor`?

La respuesta: Cloudflare Access pide un código por email en la web y en el conector, y `servidor` valida el JWT que firma Cloudflare.

## Las decisiones

- **Cloudflare Access protege todo el origen, con One-time PIN.** El estudiante escribe su email y el código que recibe. No hay contraseñas.
- **Access hace también de servidor OAuth del conector** (Managed OAuth). La web y el conector comparten una sola identidad. Ninguna doc confirma esa combinación con Claude, así que un prototipo la prueba antes de construir ([#80](https://github.com/jfdg01/examenes/issues/80)).
- **`servidor` valida el JWT de `Cf-Access-Jwt-Assertion`** y saca el email. `servidor` escucha solo en `127.0.0.1`, y aun así valida la firma: una cabecera sin firmar la falsifica cualquier proceso de la máquina.
- **`estudiantes.toml` asocia cada email a un estudiante.** Un email sin estudiante recibe un `403`. Las materias salen de la carpeta del estudiante, y no del archivo.

## Las alternativas

- **Tailscale, con la identidad de `tailscale serve`.** Cada estudiante instala Tailscale en todos sus dispositivos y la mantiene activa. Claude no llega al conector, porque llama desde fuera de la tailnet.
- **Un login propio en Rust.** Contraseñas, enlaces por email y un servidor OAuth para el conector: la parte más fácil de hacer mal en seguridad.
- **Cabeceras estáticas en el conector.** Una clave compartida no distingue a un estudiante de otro.
