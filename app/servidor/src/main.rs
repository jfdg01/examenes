use std::collections::HashMap;
use std::path::PathBuf;

use servidor::{Access, Identidad};

#[derive(rust_embed::Embed)]
#[folder = "../interfaz/dist"]
#[allow_missing = true]
struct Dist;

const USO: &str = "uso: servidor <raiz> [direccion] (--estudiante <nombre> | --equipo <url> --aud <aud>) | servidor comprobar <raiz> \
     | servidor copiar <raiz>/<estudiante>/<materia> <raiz>/<otro-estudiante>";

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "comprobar") {
        let [_, raiz] = args.as_slice() else { salir(USO) };
        std::process::exit(if servidor::comprobar(std::path::Path::new(raiz)) { 0 } else { 1 });
    }
    if args.first().is_some_and(|a| a == "copiar") {
        let [_, materia, estudiante] = args.as_slice() else { salir(USO) };
        let copia = servidor::copiar(std::path::Path::new(materia), std::path::Path::new(estudiante));
        println!("{}", copia.unwrap_or_else(|e| salir(&e)).display());
        return;
    }
    let corte = args.iter().position(|a| a.starts_with("--")).unwrap_or(args.len());
    let (posicionales, opciones) = args.split_at(corte);
    let opciones: HashMap<&str, &str> = opciones
        .chunks(2)
        .map(|par| match par {
            [clave, valor] => (clave.as_str(), valor.as_str()),
            _ => salir(USO),
        })
        .collect();
    let raiz = PathBuf::from(posicionales.first().unwrap_or_else(|| salir(USO)));
    let direccion = posicionales.get(1).map_or("127.0.0.1:8602", String::as_str);

    let identidad = match (opciones.get("--estudiante"), opciones.get("--equipo"), opciones.get("--aud"), opciones.len()) {
        (Some(nombre), None, None, 1) => Identidad::Fija(nombre.to_string()),
        (None, Some(equipo), Some(aud), 2) => {
            let ruta = raiz.join("estudiantes.toml");
            let texto = std::fs::read_to_string(&ruta).unwrap_or_else(|e| salir(&format!("{}: {e}", ruta.display())));
            let estudiantes = servidor::leer_estudiantes(&texto).unwrap_or_else(|e| salir(&format!("{}: {e}", ruta.display())));
            Identidad::Access(Box::new(Access::new(equipo, aud, estudiantes)))
        }
        _ => salir(USO),
    };

    let oyente = tokio::net::TcpListener::bind(direccion).await.expect("la dirección está ocupada");
    println!("Sirvo {} en http://{direccion}/", raiz.display());
    let mut terminar = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
    axum::serve(oyente, servidor::app(raiz, Dist::get, identidad))
        .with_graceful_shutdown(async move {
            terminar.recv().await;
        })
        .await
        .unwrap();
}

fn salir(mensaje: &str) -> ! {
    eprintln!("{mensaje}");
    std::process::exit(2)
}
