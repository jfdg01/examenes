use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use nucleo::{EstadoDelPdf, PdfSuelto};
use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

use crate::{Carpetas, Cerrojo, Estado, Estudiante, Fallo, error_interno, leer_materia, un_nombre};

pub(crate) const TROZO: usize = 20 << 20;
const TOPE: u64 = 200 << 20;

pub(crate) struct Subida {
    paginas: u32,
    fallo: bool,
}

pub(crate) fn cortadas(raiz: &std::path::Path) -> HashMap<PathBuf, Subida> {
    let entradas = |carpeta: PathBuf| std::fs::read_dir(carpeta).into_iter().flatten().flatten().map(|e| e.path());
    let materias = entradas(raiz.to_path_buf()).flat_map(entradas);
    let mut cortadas = HashMap::new();
    for taller in materias.flat_map(|materia| entradas(materia.join(".subidas"))) {
        if let Err(e) = std::fs::remove_dir_all(&taller) {
            eprintln!("{}: {e}", taller.display());
        }
        cortadas.insert(taller, Subida { paginas: 0, fallo: true });
    }
    cortadas
}

#[derive(Deserialize)]
pub(crate) struct Trozo {
    desde: u64,
    total: u64,
}

fn no_vale(estado: StatusCode, texto: impl IntoResponse) -> Result<Response, Fallo> {
    Ok((estado, texto).into_response())
}

pub(crate) async fn subir(
    State(carpetas): Estado,
    dir: Estudiante,
    Path((materia, nombre)): Path<(String, String)>,
    Query(Trozo { desde, total }): Query<Trozo>,
    bytes: Bytes,
) -> Result<Response, Fallo> {
    leer_materia(&dir, &materia).await?;
    let nombre: String = nombre.nfc().collect();
    if !un_nombre(&nombre) || !nombre.ends_with(".pdf") || nombre.contains(['#', '%', '?']) {
        return no_vale(StatusCode::BAD_REQUEST, "El nombre acaba en .pdf, y no lleva #, % ni ?");
    }
    let hasta = desde + bytes.len() as u64;
    if total > TOPE {
        return no_vale(StatusCode::PAYLOAD_TOO_LARGE, "Un PDF tiene 200 MB como mucho");
    }
    if bytes.is_empty() || hasta > total {
        return no_vale(StatusCode::BAD_REQUEST, "El PDF llega vacío o cambia al subirlo");
    }
    let carpeta = dir.carpeta.join(&materia);
    let cerrojo = carpetas.cerrojo(&dir, &materia).await;
    if tokio::fs::try_exists(carpeta.join("pdfs").join(&nombre)).await.map_err(error_interno)? {
        return no_vale(StatusCode::CONFLICT, "La materia ya tiene un PDF con ese nombre");
    }
    let taller = carpeta.join(".subidas").join(&nombre);
    if carpetas.subidas.lock().unwrap().get(&taller).is_some_and(|s| !s.fallo) {
        return no_vale(StatusCode::CONFLICT, "Ese PDF ya se está procesando");
    }
    let pdf = taller.join("pdfs").join(&nombre);
    if desde == 0 {
        carpetas.subidas.lock().unwrap().remove(&taller);
        borrar(&taller).await?;
        tokio::fs::create_dir_all(taller.join("pdfs")).await.map_err(error_interno)?;
    }
    if tokio::fs::metadata(&pdf).await.map_or(0, |m| m.len()) != desde {
        return no_vale(StatusCode::CONFLICT, "La subida se cortó: empieza otra vez");
    }
    anadir(&pdf, &bytes).await?;
    if hasta < total {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let Ok(paginas) = tokio::task::spawn_blocking(move || banco::paginas(&pdf)).await.map_err(error_interno)? else {
        borrar(&taller).await?;
        return no_vale(StatusCode::UNPROCESSABLE_ENTITY, "No es un PDF, o pide una contraseña");
    };
    if let Some(igual) = el_mismo(&carpetas, &carpeta, &taller).await? {
        borrar(&taller).await?;
        return no_vale(StatusCode::CONFLICT, format!("La materia ya tiene este PDF, con el nombre {igual}"));
    }
    carpetas.subidas.lock().unwrap().insert(taller.clone(), Subida { paginas, fallo: false });
    drop(cerrojo);
    tokio::spawn(procesar(carpetas, dir, materia, taller));
    Ok(StatusCode::ACCEPTED.into_response())
}

async fn el_mismo(carpetas: &Carpetas, materia: &std::path::Path, taller: &std::path::Path) -> Result<Option<String>, Fallo> {
    let dentro = |taller: &std::path::Path| Some(taller.join("pdfs").join(taller.file_name()?));
    let nuevo = dentro(taller);
    let talleres = materia.join(".subidas");
    let mut otros: Vec<PathBuf> =
        carpetas.subidas.lock().unwrap().keys().filter(|t| t.starts_with(&talleres)).filter_map(|t| dentro(t)).collect();
    let pdfs = materia.join("pdfs");
    tokio::task::spawn_blocking(move || {
        let Some(nuevo) = nuevo else { return Ok(None) };
        otros.extend(std::fs::read_dir(pdfs).into_iter().flatten().flatten().map(|e| e.path()));
        let largo = std::fs::metadata(&nuevo)?.len();
        otros.retain(|otro| std::fs::metadata(otro).is_ok_and(|m| m.is_file() && m.len() == largo));
        if otros.is_empty() {
            return Ok(None);
        }
        let bytes = std::fs::read(&nuevo)?;
        for otro in otros {
            if std::fs::read(&otro)? == bytes {
                return Ok(otro.file_name().map(|n| n.to_string_lossy().into_owned()));
            }
        }
        Ok(None)
    })
    .await
    .map_err(error_interno)?
    .map_err(|e: std::io::Error| error_interno(e))
}

async fn anadir(pdf: &std::path::Path, bytes: &[u8]) -> Result<(), Fallo> {
    use tokio::io::AsyncWriteExt;
    let mut archivo = tokio::fs::OpenOptions::new().create(true).append(true).open(pdf).await.map_err(error_interno)?;
    archivo.write_all(bytes).await.map_err(error_interno)?;
    archivo.sync_all().await.map_err(error_interno)
}

async fn borrar(taller: &std::path::Path) -> Result<(), Fallo> {
    match tokio::fs::remove_dir_all(taller).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(error_interno(e)),
        _ => Ok(()),
    }
}

async fn procesar(carpetas: Arc<Carpetas>, dir: Estudiante, materia: String, taller: PathBuf) {
    let _turno = carpetas.turno.acquire().await;
    let en = taller.clone();
    let mut hecho = tokio::task::spawn_blocking(move || banco::sacar(&en)).await.unwrap_or_else(|e| Err(e.to_string()));
    let cerrojo = carpetas.cerrojo(&dir, &materia).await;
    if hecho.is_ok() {
        hecho = mover(&cerrojo, &taller, &dir.carpeta.join(&materia)).map_err(|e| e.to_string());
    }
    if let Err(e) = tokio::fs::remove_dir_all(&taller).await {
        eprintln!("{}: {e}", taller.display());
    }
    let mut subidas = carpetas.subidas.lock().unwrap();
    match hecho {
        Ok(()) => {
            subidas.remove(&taller);
        }
        Err(e) => {
            eprintln!("{}: {e}", taller.display());
            subidas.entry(taller).and_modify(|s| s.fallo = true);
        }
    }
}

fn mover(_cerrojo: &Cerrojo, taller: &std::path::Path, materia: &std::path::Path) -> std::io::Result<()> {
    for carpeta in ["paginas", "texto", "pdfs"] {
        std::fs::create_dir_all(materia.join(carpeta))?;
        for entrada in std::fs::read_dir(taller.join(carpeta))? {
            let entrada = entrada?;
            std::fs::rename(entrada.path(), materia.join(carpeta).join(entrada.file_name()))?;
        }
    }
    Ok(())
}

fn hechas(taller: &std::path::Path) -> u32 {
    let entradas = std::fs::read_dir(taller.join("paginas")).into_iter().flatten().flatten();
    entradas.filter(|e| e.path().extension().is_some_and(|x| x == "webp")).count() as u32
}

pub(crate) async fn sueltos(
    State(carpetas): Estado,
    dir: Estudiante,
    Path(materia): Path<String>,
) -> Result<Json<Vec<PdfSuelto>>, Fallo> {
    let temario = leer_materia(&dir, &materia).await?.pdfs;
    let carpeta = dir.carpeta.join(&materia);
    let _cerrojo = carpetas.cerrojo(&dir, &materia).await;
    let subidos = std::fs::read_dir(carpeta.join("pdfs")).into_iter().flatten().flatten();
    let mut lista: Vec<PdfSuelto> = subidos
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|nombre| nombre.ends_with(".pdf") && !temario.contains_key(nombre))
        .map(|nombre| PdfSuelto { nombre, estado: EstadoDelPdf::Listo })
        .collect();
    for (taller, subida) in carpetas.subidas.lock().unwrap().iter() {
        if taller.parent() != Some(&carpeta.join(".subidas")) {
            continue;
        }
        let estado = match subida.fallo {
            true => EstadoDelPdf::Fallo,
            false => EstadoDelPdf::Procesando { hechas: hechas(taller), paginas: subida.paginas },
        };
        lista.push(PdfSuelto { nombre: taller.file_name().unwrap_or_default().to_string_lossy().into_owned(), estado });
    }
    lista.sort_by(|a, b| a.nombre.cmp(&b.nombre));
    Ok(Json(lista))
}
