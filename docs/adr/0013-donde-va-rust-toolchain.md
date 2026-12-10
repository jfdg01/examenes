# ¿Dónde va `rust-toolchain.toml`?

`rust-toolchain.toml` fija Rust y el target de WASM ([`30ef103`](https://github.com/jfdg01/examenes/commit/30ef103b1f9f8a84ff0707ee7564ba0066161bd0)) y trae `rust-analyzer` ([`8657b70`](https://github.com/jfdg01/examenes/commit/8657b7063781726f92475b53bd1afd4225ee8527)). ¿Va en la raíz del repo o en `app/`?

La respuesta: en la raíz, y no en `app/`.

## Las decisiones

- **El archivo vive en la raíz.** `rustup` lo busca desde el directorio de trabajo hacia arriba, y `banco` corre desde la raíz, con rutas como `estudiantes/gara/ps`. Un archivo en `app/` no lo vería.
- **Un solo archivo fija el toolchain de todo el repo.** El hook, el pre-commit y `instalar.sh` usan el mismo Rust.

## Las alternativas

- **`rust-toolchain.toml` en `app/`.** `cargo` corre desde `app/` con `--manifest-path`, pero `rustup` mira el directorio de trabajo, y `banco` desde la raíz usaría otro Rust.
- **`rust-version` en `Cargo.toml`.** Comprueba una versión mínima, y no instala el target de WASM ni los componentes.
