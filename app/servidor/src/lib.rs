#![allow(clippy::result_large_err)]

use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::get;
use nucleo::desarrollo::LineaDeDesarrollo;
use nucleo::{Datos, Guardado, Materia, MateriaDeLaLista, Nota, Pregunta, PreguntaDeDesarrollo, Respuesta};
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeDir;

struct Carpetas {
    raiz: PathBuf,
    interfaz: PathBuf,
    cerrojo: tokio::sync::Mutex<()>,
}

type Estado = State<Arc<Carpetas>>;

pub fn app(raiz: PathBuf, interfaz: PathBuf) -> Router {
    let assets = ServeDir::new(interfaz.join("assets"));
    Router::new()
        .route("/", get(la_interfaz))
        .route("/api/materias", get(materias))
        .route("/{materia}", get(|Path(materia): Path<String>| async move { Redirect::permanent(&format!("/{materia}/")) }))
        .route("/{materia}/", get(pagina))
        .route("/{materia}/api/inicio", get(inicio))
        .route("/{materia}/api/respuestas", axum::routing::post(responder))
        .route("/{materia}/api/desarrollo", axum::routing::post(desarrollar))
        .route("/{materia}/api/preguntas", axum::routing::put(editar))
        .route("/{materia}/api/notas", get(leer_notas).post(anotar))
        .route("/{materia}/api/ronda", get(leer_ronda).put(guardar_ronda))
        .route(
            "/{materia}/paginas/{archivo}",
            get(|e, Path((materia, archivo))| servir(e, materia, "paginas", archivo, "image/webp")),
        )
        .route(
            "/{materia}/pdfs/{archivo}",
            get(|e, Path((materia, archivo))| servir(e, materia, "pdfs", archivo, "application/pdf")),
        )
        .nest_service("/assets", assets)
        .with_state(Arc::new(Carpetas { raiz, interfaz, cerrojo: Default::default() }))
        .layer(CompressionLayer::new().gzip(true))
}

fn un_nombre(nombre: &str) -> bool {
    let mut partes = std::path::Path::new(nombre).components();
    let uno = matches!((partes.next(), partes.next()), (Some(std::path::Component::Normal(_)), None));
    uno && !nombre.starts_with('.')
}

async fn servir(
    State(carpetas): Estado,
    materia: String,
    carpeta: &str,
    archivo: String,
    tipo: &'static str,
) -> Result<Response, Response> {
    leer_materia(&carpetas, &materia).await?;
    if !un_nombre(&archivo) {
        return Err(StatusCode::NOT_FOUND.into_response());
    }
    let bytes = tokio::fs::read(carpetas.raiz.join(&materia).join(carpeta).join(archivo))
        .await
        .map_err(|_| StatusCode::NOT_FOUND.into_response())?;
    Ok(([(axum::http::header::CONTENT_TYPE, tipo)], bytes).into_response())
}

async fn leer_materia(carpetas: &Carpetas, materia: &str) -> Result<Materia, Response> {
    if !un_nombre(materia) {
        return Err(StatusCode::NOT_FOUND.into_response());
    }
    let texto = tokio::fs::read(carpetas.raiz.join(materia).join("materia.json"))
        .await
        .map_err(|_| StatusCode::NOT_FOUND.into_response())?;
    serde_json::from_slice(&texto).map_err(error_interno)
}

fn clave_alfabetica(texto: &str) -> String {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    texto.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
}

async fn materias(State(carpetas): Estado) -> Result<axum::Json<Vec<MateriaDeLaLista>>, Response> {
    let mut lista = Vec::new();
    let mut entradas = tokio::fs::read_dir(&carpetas.raiz).await.map_err(error_interno)?;
    while let Some(entrada) = entradas.next_entry().await.map_err(error_interno)? {
        let Ok(carpeta) = entrada.file_name().into_string() else { continue };
        match leer_materia(&carpetas, &carpeta).await {
            Ok(materia) if materia.congelado => {}
            Ok(materia) => lista.push(MateriaDeLaLista { carpeta, titulo: materia.titulo }),
            Err(e) if e.status() == StatusCode::NOT_FOUND => {}
            Err(e) => return Err(e),
        }
    }
    lista.sort_by_cached_key(|m| (clave_alfabetica(&m.titulo), m.carpeta.clone()));
    Ok(axum::Json(lista))
}

async fn la_interfaz(State(carpetas): Estado) -> Result<Html<Vec<u8>>, Response> {
    let html = tokio::fs::read(carpetas.interfaz.join("index.html")).await.map_err(error_interno)?;
    Ok(Html(html))
}

async fn pagina(State(carpetas): Estado, Path(materia): Path<String>) -> Result<Html<Vec<u8>>, Response> {
    leer_materia(&carpetas, &materia).await?;
    la_interfaz(State(carpetas)).await
}

async fn leer_si_existe(ruta: PathBuf) -> Result<Vec<u8>, Response> {
    match tokio::fs::read(ruta).await {
        Ok(texto) => Ok(texto),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(error_interno(e)),
    }
}

async fn leer_lista<T: serde::de::DeserializeOwned>(
    carpetas: &Carpetas,
    materia: &str,
    archivo: &str,
) -> Result<Vec<T>, Response> {
    let texto = leer_si_existe(carpetas.raiz.join(materia).join(archivo)).await?;
    if texto.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_slice(&texto).map_err(error_interno)
}

async fn escribir(ruta: PathBuf, texto: impl AsRef<[u8]>) -> Result<(), Response> {
    use tokio::io::AsyncWriteExt;
    let nombre = ruta.file_name().ok_or_else(|| error_interno("una ruta sin archivo"))?.to_string_lossy();
    let temporal = ruta.with_file_name(format!(".{nombre}.tmp"));
    let mut archivo = tokio::fs::File::create(&temporal).await.map_err(error_interno)?;
    archivo.write_all(texto.as_ref()).await.map_err(error_interno)?;
    archivo.sync_all().await.map_err(error_interno)?;
    tokio::fs::rename(temporal, ruta).await.map_err(error_interno)
}

async fn editar(
    State(carpetas): Estado,
    Path(materia): Path<String>,
    axum::Json(nueva): axum::Json<Pregunta>,
) -> Result<StatusCode, Response> {
    leer_materia(&carpetas, &materia).await?;
    let _cerrojo = carpetas.cerrojo.lock().await;
    let mut banco: Vec<Pregunta> = leer_lista(&carpetas, &materia, "preguntas.json").await?;
    let q = banco.iter_mut().find(|q| q.id == nueva.id).ok_or_else(|| StatusCode::NOT_FOUND.into_response())?;
    let en_blanco = std::iter::once(&nueva.pregunta)
        .chain(std::iter::once(&nueva.correcta).chain(&nueva.distractores).flat_map(|o| [&o.texto, &o.explicacion]))
        .any(|t| t.trim().is_empty());
    let solo_textos =
        (&q.concepto, &q.apartado, q.distractores.len()) == (&nueva.concepto, &nueva.apartado, nueva.distractores.len());
    if !solo_textos || en_blanco {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, "solo cambian los textos, y ninguno va en blanco").into_response());
    }
    *q = nueva;
    let texto = serde_json::to_string_pretty(&banco).map_err(error_interno)? + "\n";
    escribir(carpetas.raiz.join(&materia).join("preguntas.json"), texto).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn leer_historial<T: serde::de::DeserializeOwned>(
    _cerrojo: &tokio::sync::MutexGuard<'_, ()>,
    carpetas: &Carpetas,
    materia: &str,
    archivo: &str,
) -> Result<Vec<T>, Response> {
    let texto = leer_si_existe(carpetas.raiz.join(materia).join(archivo)).await?;
    texto
        .split(|&b| b == b'\n')
        .filter(|linea| !linea.trim_ascii().is_empty())
        .map(|linea| serde_json::from_slice(linea).map_err(error_interno))
        .collect()
}

// ADR-0002
async fn inicio(State(carpetas): Estado, Path(materia): Path<String>) -> Result<axum::Json<Datos>, Response> {
    let datos = leer_materia(&carpetas, &materia).await?;
    let _cerrojo = carpetas.cerrojo.lock().await;
    let conceptos = leer_lista(&carpetas, &materia, "conceptos.json").await?;
    let banco = leer_lista(&carpetas, &materia, "preguntas.json").await?;
    let desarrollo: Vec<PreguntaDeDesarrollo> = leer_lista(&carpetas, &materia, "desarrollo.json").await?;
    let historial = leer_historial(&_cerrojo, &carpetas, &materia, "respuestas.jsonl").await?;
    let historial_de_desarrollo = leer_historial(&_cerrojo, &carpetas, &materia, "desarrollo.jsonl").await?;
    Ok(axum::Json(Datos { materia: datos, banco, conceptos, desarrollo, historial, historial_de_desarrollo }))
}

async fn responder(
    State(carpetas): Estado,
    Path(materia): Path<String>,
    axum::Json(respuestas): axum::Json<Vec<Respuesta>>,
) -> Result<StatusCode, Response> {
    leer_materia(&carpetas, &materia).await?;
    let _cerrojo = carpetas.cerrojo.lock().await;
    let viejas: Vec<Respuesta> = leer_historial(&_cerrojo, &carpetas, &materia, "respuestas.jsonl").await?;
    anadir(&_cerrojo, &carpetas, &materia, "respuestas.jsonl", &viejas, &respuestas, |r| (r.id.clone(), r.ts)).await
}

async fn desarrollar(
    State(carpetas): Estado,
    Path(materia): Path<String>,
    axum::Json(lineas): axum::Json<Vec<LineaDeDesarrollo>>,
) -> Result<StatusCode, Response> {
    leer_materia(&carpetas, &materia).await?;
    let _cerrojo = carpetas.cerrojo.lock().await;
    let viejas: Vec<LineaDeDesarrollo> = leer_historial(&_cerrojo, &carpetas, &materia, "desarrollo.jsonl").await?;
    anadir(&_cerrojo, &carpetas, &materia, "desarrollo.jsonl", &viejas, &lineas, |l| {
        let (id, ts, corregida) = l.clave();
        (id.to_owned(), ts, corregida)
    })
    .await
}

async fn anadir<T: serde::Serialize, K: std::hash::Hash + Eq>(
    _cerrojo: &tokio::sync::MutexGuard<'_, ()>,
    carpetas: &Carpetas,
    materia: &str,
    archivo: &str,
    viejas: &[T],
    nuevas: &[T],
    clave: impl Fn(&T) -> K,
) -> Result<StatusCode, Response> {
    let mut vistas: std::collections::HashSet<K> = viejas.iter().map(&clave).collect();
    let mut texto = String::new();
    for l in nuevas {
        if vistas.insert(clave(l)) {
            texto += &serde_json::to_string(l).map_err(error_interno)?;
            texto += "\n";
        }
    }
    if !texto.is_empty() {
        use tokio::io::AsyncWriteExt;
        let ruta = carpetas.raiz.join(materia).join(archivo);
        let mut f = tokio::fs::OpenOptions::new().create(true).append(true).open(ruta).await.map_err(error_interno)?;
        f.write_all(texto.as_bytes()).await.map_err(error_interno)?;
        f.flush().await.map_err(error_interno)?;
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn leer_guardado(ruta: PathBuf) -> Result<Guardado, Response> {
    let texto = leer_si_existe(ruta).await?;
    if texto.is_empty() {
        return Ok(Guardado { guardada: jiff::Timestamp::UNIX_EPOCH, ronda: None, seleccion: None });
    }
    serde_json::from_slice(&texto).map_err(error_interno)
}

async fn leer_ronda(State(carpetas): Estado, Path(materia): Path<String>) -> Result<axum::Json<Guardado>, Response> {
    leer_materia(&carpetas, &materia).await?;
    let _cerrojo = carpetas.cerrojo.lock().await;
    leer_guardado(carpetas.raiz.join(&materia).join("ronda.json")).await.map(axum::Json)
}

async fn guardar_ronda(
    State(carpetas): Estado,
    Path(materia): Path<String>,
    axum::Json(guardado): axum::Json<Guardado>,
) -> Result<StatusCode, Response> {
    leer_materia(&carpetas, &materia).await?;
    let ruta = carpetas.raiz.join(&materia).join("ronda.json");
    let _cerrojo = carpetas.cerrojo.lock().await;
    let gana = nucleo::gana(leer_guardado(ruta.clone()).await?, guardado);
    let texto = serde_json::to_vec(&gana).map_err(error_interno)?;
    escribir(ruta, texto).await?;
    Ok(StatusCode::NO_CONTENT)
}

type Notas = std::collections::BTreeMap<String, String>;

async fn leer_archivo_de_notas(_cerrojo: &tokio::sync::MutexGuard<'_, ()>, ruta: PathBuf) -> Result<Notas, Response> {
    let texto = leer_si_existe(ruta).await?;
    if texto.is_empty() {
        return Ok(Notas::new());
    }
    serde_json::from_slice(&texto).map_err(error_interno)
}

async fn leer_notas(State(carpetas): Estado, Path(materia): Path<String>) -> Result<axum::Json<Notas>, Response> {
    leer_materia(&carpetas, &materia).await?;
    let _cerrojo = carpetas.cerrojo.lock().await;
    leer_archivo_de_notas(&_cerrojo, carpetas.raiz.join(&materia).join("notas.json")).await.map(axum::Json)
}

async fn anotar(
    State(carpetas): Estado,
    Path(materia): Path<String>,
    axum::Json(nota): axum::Json<Nota>,
) -> Result<StatusCode, Response> {
    leer_materia(&carpetas, &materia).await?;
    let ruta = carpetas.raiz.join(&materia).join("notas.json");
    let _cerrojo = carpetas.cerrojo.lock().await;
    let mut notas = leer_archivo_de_notas(&_cerrojo, ruta.clone()).await?;
    if nota.texto.trim().is_empty() {
        notas.remove(&nota.id);
    } else {
        notas.insert(nota.id, nota.texto);
    }
    let texto = serde_json::to_vec_pretty(&notas).map_err(error_interno)?;
    escribir(ruta, texto).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn error_interno(e: impl std::fmt::Display) -> Response {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
}
