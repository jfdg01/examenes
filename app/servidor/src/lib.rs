use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::extract::{FromRequestParts, Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::get;
use nucleo::desarrollo::LineaDeDesarrollo;
use nucleo::{Datos, Guardado, Materia, MateriaDeLaLista, Nota, Pregunta, PreguntaDeDesarrollo, Respuesta};
use tower_http::compression::CompressionLayer;

mod acceso;
mod conector;
mod escritura;
mod llave;
mod subida;

pub use acceso::{Access, leer_estudiantes};

pub type Interfaz = fn(&str) -> Option<rust_embed::EmbeddedFile>;

pub enum Identidad {
    Fija(String),
    Access(Box<Access>),
}

struct Carpetas {
    raiz: PathBuf,
    interfaz: Interfaz,
    identidad: Identidad,
    cerrojos: std::sync::Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>,
    subidas: std::sync::Mutex<HashMap<PathBuf, subida::Subida>>,
    turno: tokio::sync::Semaphore,
    llaves: tokio::sync::Mutex<()>,
}

enum Fallo {
    Estado(StatusCode),
    Banco(banco::Informe),
    SinEstudiante,
    Interno(String),
}

impl IntoResponse for Fallo {
    fn into_response(self) -> Response {
        match self {
            Fallo::Estado(estado) => estado.into_response(),
            Fallo::Banco(informe) => (StatusCode::UNPROCESSABLE_ENTITY, axum::Json(informe)).into_response(),
            Fallo::SinEstudiante => (StatusCode::FORBIDDEN, Html(acceso::SIN_ESTUDIANTE)).into_response(),
            Fallo::Interno(texto) => (StatusCode::INTERNAL_SERVER_ERROR, texto).into_response(),
        }
    }
}

const NO_ESTA: Fallo = Fallo::Estado(StatusCode::NOT_FOUND);

type Estado = State<Arc<Carpetas>>;
type Cerrojo = tokio::sync::OwnedMutexGuard<()>;

impl Carpetas {
    async fn cerrojo(&self, dir: &Estudiante, materia: &str) -> Cerrojo {
        let mutex = self.cerrojos.lock().unwrap().entry(dir.carpeta.join(materia)).or_default().clone();
        mutex.lock_owned().await
    }
}

// ADR-0015
#[derive(Clone)]
struct Estudiante {
    carpeta: PathBuf,
    email: String,
}

impl FromRequestParts<Arc<Carpetas>> for Estudiante {
    type Rejection = Fallo;

    async fn from_request_parts(partes: &mut axum::http::request::Parts, carpetas: &Arc<Carpetas>) -> Result<Self, Fallo> {
        let (nombre, email) = match &carpetas.identidad {
            Identidad::Fija(nombre) => (nombre.clone(), nombre.clone()),
            Identidad::Access(access) => access.estudiante(&partes.headers).await?,
        };
        Ok(Estudiante { carpeta: carpetas.raiz.join(nombre), email })
    }
}

pub fn app(raiz: PathBuf, interfaz: Interfaz, identidad: Identidad) -> Router {
    if let Identidad::Fija(nombre) = &identidad {
        assert!(un_nombre(nombre), "`{nombre}` no es un nombre de carpeta");
    }
    let carpetas = Arc::new(Carpetas {
        raiz,
        interfaz,
        identidad,
        cerrojos: Default::default(),
        subidas: Default::default(),
        turno: tokio::sync::Semaphore::new(1),
        llaves: Default::default(),
    });
    Router::new()
        .merge(conector::rutas(carpetas.clone()))
        .route("/salud", get(|| async { "ok" }))
        .route("/", get(la_interfaz))
        .route("/api/materias", get(materias))
        .route("/{materia}", get(|Path(materia): Path<String>| async move { Redirect::permanent(&format!("/{materia}/")) }))
        .route("/{materia}/", get(pagina))
        .route("/{materia}/api/inicio", get(inicio))
        .route("/{materia}/api/respuestas", axum::routing::post(responder))
        .route("/{materia}/api/desarrollo", axum::routing::post(desarrollar))
        .route("/{materia}/api/preguntas", axum::routing::put(editar))
        .route("/{materia}/api/notas", get(leer_notas).post(anotar))
        .route("/{materia}/api/pdfs", get(subida::sueltos))
        .route("/{materia}/api/llave", axum::routing::post(llave::crear))
        .route("/{materia}/api/ronda", get(leer_ronda).put(guardar_ronda))
        .route(
            "/{materia}/paginas/{archivo}",
            get(|e: Estudiante, Path((materia, archivo))| servir(e, materia, "paginas", archivo, "image/webp")),
        )
        .route(
            "/{materia}/pdfs/{archivo}",
            get(|e: Estudiante, Path((materia, archivo))| servir(e, materia, "pdfs", archivo, "application/pdf"))
                .put(subida::subir)
                .layer(axum::extract::DefaultBodyLimit::max(subida::TROZO)),
        )
        .route("/assets/{*ruta}", get(asset))
        .route("/sw.js", get(service_worker))
        .with_state(carpetas)
        .layer(CompressionLayer::new().gzip(true))
}

fn un_nombre(nombre: &str) -> bool {
    let mut partes = std::path::Path::new(nombre).components();
    let uno = matches!((partes.next(), partes.next()), (Some(std::path::Component::Normal(_)), None));
    uno && !nombre.starts_with('.')
}

async fn servir(dir: Estudiante, materia: String, carpeta: &str, archivo: String, tipo: &'static str) -> Result<Response, Fallo> {
    leer_materia(&dir, &materia).await?;
    if !un_nombre(&archivo) {
        return Err(NO_ESTA);
    }
    let bytes = tokio::fs::read(dir.carpeta.join(&materia).join(carpeta).join(archivo)).await.map_err(|_| NO_ESTA)?;
    use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
    Ok(([(CONTENT_TYPE, tipo), (CACHE_CONTROL, "private")], bytes).into_response())
}

async fn leer_materia(dir: &Estudiante, materia: &str) -> Result<Materia, Fallo> {
    if !un_nombre(materia) {
        return Err(NO_ESTA);
    }
    let texto = tokio::fs::read(dir.carpeta.join(materia).join("materia.json")).await.map_err(|_| NO_ESTA)?;
    serde_json::from_slice(&texto).map_err(error_interno)
}

fn clave_alfabetica(texto: &str) -> String {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    texto.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
}

async fn materias(State(carpetas): Estado, dir: Estudiante) -> Result<axum::Json<Vec<MateriaDeLaLista>>, Fallo> {
    let mut lista = Vec::new();
    let mut entradas = match tokio::fs::read_dir(&dir.carpeta).await {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(axum::Json(lista)),
        entradas => entradas.map_err(error_interno)?,
    };
    while let Some(entrada) = entradas.next_entry().await.map_err(error_interno)? {
        let Ok(carpeta) = entrada.file_name().into_string() else { continue };
        match leer_materia(&dir, &carpeta).await {
            Ok(materia) if materia.congelado => {}
            Ok(materia) => {
                let banco: Vec<Pregunta> =
                    leer_o(dir.carpeta.join(&carpeta).join("preguntas.json"), Vec::new()).await.unwrap_or_default();
                let cerrojo = carpetas.cerrojo(&dir, &carpeta).await;
                let historial: Vec<Respuesta> =
                    leer_historial(&cerrojo, &dir, &carpeta, "respuestas.jsonl").await.unwrap_or_default();
                let ahora = jiff::Timestamp::now().as_second();
                lista.push(MateriaDeLaLista::new(carpeta, materia, &banco, &historial, ahora));
            }
            Err(_) => {}
        }
    }
    lista.sort_by_cached_key(|m| (clave_alfabetica(&m.titulo), m.carpeta.clone()));
    Ok(axum::Json(lista))
}

async fn la_interfaz(State(carpetas): Estado, _: Estudiante) -> Result<Html<Vec<u8>>, Fallo> {
    let html = (carpetas.interfaz)("index.html").ok_or_else(|| error_interno("falta index.html"))?;
    Ok(Html(html.data.into_owned()))
}

async fn asset(e: Estado, Path(ruta): Path<String>) -> Response {
    archivo_de_la_interfaz(e, &format!("assets/{ruta}"))
}

fn archivo_de_la_interfaz(State(carpetas): Estado, ruta: &str) -> Response {
    match (carpetas.interfaz)(ruta) {
        Some(archivo) => {
            ([(axum::http::header::CONTENT_TYPE, archivo.metadata.mimetype().to_owned())], archivo.data).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn service_worker(e: Estado) -> Response {
    ([(axum::http::header::CACHE_CONTROL, "no-cache")], archivo_de_la_interfaz(e, "sw.js")).into_response()
}

async fn pagina(e: Estado, dir: Estudiante, Path(materia): Path<String>) -> Result<Html<Vec<u8>>, Fallo> {
    leer_materia(&dir, &materia).await?;
    la_interfaz(e, dir).await
}

async fn leer_si_existe(ruta: PathBuf) -> Result<Vec<u8>, Fallo> {
    match tokio::fs::read(ruta).await {
        Ok(texto) => Ok(texto),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(error_interno(e)),
    }
}

async fn leer_o<T: serde::de::DeserializeOwned>(ruta: PathBuf, defecto: T) -> Result<T, Fallo> {
    let texto = leer_si_existe(ruta).await?;
    if texto.is_empty() {
        return Ok(defecto);
    }
    serde_json::from_slice(&texto).map_err(error_interno)
}

async fn escribir(ruta: PathBuf, texto: impl AsRef<[u8]>) -> Result<(), Fallo> {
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
    dir: Estudiante,
    Path(materia): Path<String>,
    axum::Json(nueva): axum::Json<Pregunta>,
) -> Result<Response, Fallo> {
    leer_materia(&dir, &materia).await?;
    let _cerrojo = carpetas.cerrojo(&dir, &materia).await;
    let carpeta = dir.carpeta.join(&materia);
    let antes = escritura::leer_el_banco(&_cerrojo, &carpeta).await?;
    let mut despues = antes.clone();
    let q = despues.preguntas.iter_mut().find(|q| q.id == nueva.id).ok_or(NO_ESTA)?;
    if (&q.concepto, &q.apartado, q.distractores.len()) != (&nueva.concepto, &nueva.apartado, nueva.distractores.len()) {
        let informe = banco::Informe { errores: vec!["solo cambian los textos".into()], avisos: Vec::new() };
        return Err(Fallo::Banco(informe));
    }
    *q = nueva;
    let informes = escritura::guardar(&_cerrojo, &dir, &carpeta, "web", antes, despues).await?;
    Ok(axum::Json(informes.despues).into_response())
}

pub fn comprobar(raiz: &std::path::Path) -> bool {
    let estudiantes = match std::fs::read_dir(raiz) {
        Ok(estudiantes) => estudiantes,
        Err(e) => {
            println!("{}: {e}", raiz.display());
            return false;
        }
    };
    let mut materias: Vec<PathBuf> = estudiantes
        .flatten()
        .flat_map(|e| std::fs::read_dir(e.path()).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|carpeta| carpeta.join("materia.json").is_file())
        .collect();
    materias.sort();
    let mut rotas = Vec::new();
    for carpeta in &materias {
        let nombre = carpeta.strip_prefix(raiz).unwrap_or(carpeta).display();
        println!("== {nombre}");
        match banco::leer_banco(carpeta).and_then(|b| banco::examinar_en(carpeta, &b)) {
            Ok(informe) => {
                informe.errores.iter().for_each(|e| println!("{e}"));
                informe.avisos.iter().for_each(|a| println!("Aviso: {a}"));
                if !informe.errores.is_empty() {
                    rotas.push(format!("{nombre} ({} errores)", informe.errores.len()));
                }
            }
            Err(e) => {
                println!("{e}");
                rotas.push(format!("{nombre} (no se lee)"));
            }
        }
    }
    if !rotas.is_empty() {
        println!("Materias rotas: {}", rotas.join(", "));
    }
    rotas.is_empty()
}

const DEL_BANCO: [&str; 4] = ["conceptos.json", "desarrollo.json", "materia.json", "preguntas.json"];
const DEL_TEMARIO: [&str; 3] = ["paginas", "pdfs", "texto"];

pub fn copiar(materia: &std::path::Path, estudiante: &std::path::Path) -> Result<PathBuf, String> {
    let nombre = materia.file_name().and_then(|n| n.to_str()).filter(|n| un_nombre(n)).ok_or("la materia no tiene nombre")?;
    let destino = estudiante.join(nombre);
    if !materia.join("materia.json").is_file() {
        return Err(format!("{} no es una materia", materia.display()));
    }
    if !estudiante.is_dir() {
        return Err(format!("{} no es la carpeta de un estudiante", estudiante.display()));
    }
    if destino.exists() {
        return Err(format!("{} ya existe", destino.display()));
    }
    let temporal = estudiante.join(format!(".{nombre}.tmp"));
    if temporal.exists() {
        std::fs::remove_dir_all(&temporal).map_err(|e| format!("{}: {e}", temporal.display()))?;
    }
    copiar_a(materia, &temporal).and_then(|()| std::fs::rename(&temporal, &destino)).map_err(|e| e.to_string())?;
    Ok(destino)
}

fn copiar_a(materia: &std::path::Path, copia: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir(copia)?;
    for archivo in DEL_BANCO.iter().filter(|a| materia.join(a).is_file()) {
        std::fs::copy(materia.join(archivo), copia.join(archivo))?;
    }
    for carpeta in DEL_TEMARIO.iter().filter(|c| materia.join(c).is_dir()) {
        copiar_carpeta(&materia.join(carpeta), &copia.join(carpeta))?;
    }
    Ok(())
}

fn copiar_carpeta(de: &std::path::Path, a: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir(a)?;
    for entrada in std::fs::read_dir(de)? {
        let entrada = entrada?;
        let destino = a.join(entrada.file_name());
        if entrada.path().is_dir() {
            copiar_carpeta(&entrada.path(), &destino)?;
        } else {
            std::fs::copy(entrada.path(), destino)?;
        }
    }
    Ok(())
}

async fn leer_historial<T: serde::de::DeserializeOwned>(
    _cerrojo: &Cerrojo,
    dir: &Estudiante,
    materia: &str,
    archivo: &str,
) -> Result<Vec<T>, Fallo> {
    let texto = leer_si_existe(dir.carpeta.join(materia).join(archivo)).await?;
    nucleo::lineas_enteras(&texto).map(|linea| serde_json::from_slice(linea).map_err(error_interno)).collect()
}

// ADR-0002
async fn inicio(State(carpetas): Estado, dir: Estudiante, Path(materia): Path<String>) -> Result<axum::Json<Datos>, Fallo> {
    let datos = leer_materia(&dir, &materia).await?;
    let _cerrojo = carpetas.cerrojo(&dir, &materia).await;
    let conceptos = leer_o(dir.carpeta.join(&materia).join("conceptos.json"), Vec::new()).await?;
    let banco = leer_o(dir.carpeta.join(&materia).join("preguntas.json"), Vec::new()).await?;
    let desarrollo: Vec<PreguntaDeDesarrollo> = leer_o(dir.carpeta.join(&materia).join("desarrollo.json"), Vec::new()).await?;
    let historial = leer_historial(&_cerrojo, &dir, &materia, "respuestas.jsonl").await?;
    let historial_de_desarrollo = leer_historial(&_cerrojo, &dir, &materia, "desarrollo.jsonl").await?;
    Ok(axum::Json(Datos { materia: datos, banco, conceptos, desarrollo, historial, historial_de_desarrollo }))
}

async fn responder(
    State(carpetas): Estado,
    dir: Estudiante,
    Path(materia): Path<String>,
    axum::Json(respuestas): axum::Json<Vec<Respuesta>>,
) -> Result<StatusCode, Fallo> {
    leer_materia(&dir, &materia).await?;
    let _cerrojo = carpetas.cerrojo(&dir, &materia).await;
    let viejas: Vec<Respuesta> = leer_historial(&_cerrojo, &dir, &materia, "respuestas.jsonl").await?;
    anadir(&_cerrojo, &dir, &materia, "respuestas.jsonl", &viejas, &respuestas, |r| (r.id.clone(), r.ts)).await
}

async fn desarrollar(
    State(carpetas): Estado,
    dir: Estudiante,
    Path(materia): Path<String>,
    axum::Json(lineas): axum::Json<Vec<LineaDeDesarrollo>>,
) -> Result<StatusCode, Fallo> {
    leer_materia(&dir, &materia).await?;
    let _cerrojo = carpetas.cerrojo(&dir, &materia).await;
    let viejas: Vec<LineaDeDesarrollo> = leer_historial(&_cerrojo, &dir, &materia, "desarrollo.jsonl").await?;
    anadir(&_cerrojo, &dir, &materia, "desarrollo.jsonl", &viejas, &lineas, |l| {
        let (id, ts, corregida) = l.clave();
        (id.to_owned(), ts, corregida)
    })
    .await
}

async fn anadir<T: serde::Serialize, K: std::hash::Hash + Eq>(
    _cerrojo: &Cerrojo,
    dir: &Estudiante,
    materia: &str,
    archivo: &str,
    viejas: &[T],
    nuevas: &[T],
    clave: impl Fn(&T) -> K,
) -> Result<StatusCode, Fallo> {
    let mut vistas: std::collections::HashSet<K> = viejas.iter().map(&clave).collect();
    let mut texto = String::new();
    for l in nuevas {
        if vistas.insert(clave(l)) {
            texto += &serde_json::to_string(l).map_err(error_interno)?;
            texto += "\n";
        }
    }
    if !texto.is_empty() {
        anadir_lineas(&dir.carpeta.join(materia).join(archivo), &texto).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn anadir_lineas(ruta: &std::path::Path, texto: &str) -> Result<(), Fallo> {
    use tokio::io::AsyncWriteExt;
    let largo = nucleo::largo_entero(&leer_si_existe(ruta.to_path_buf()).await?);
    let mut f = tokio::fs::OpenOptions::new().create(true).append(true).open(ruta).await.map_err(error_interno)?;
    f.set_len(largo as u64).await.map_err(error_interno)?;
    f.write_all(texto.as_bytes()).await.map_err(error_interno)?;
    f.flush().await.map_err(error_interno)
}

async fn leer_guardado(ruta: PathBuf) -> Result<Guardado, Fallo> {
    leer_o(ruta, Guardado { guardada: jiff::Timestamp::UNIX_EPOCH, ronda: None, seleccion: None }).await
}

async fn leer_ronda(
    State(carpetas): Estado,
    dir: Estudiante,
    Path(materia): Path<String>,
) -> Result<axum::Json<Guardado>, Fallo> {
    leer_materia(&dir, &materia).await?;
    let _cerrojo = carpetas.cerrojo(&dir, &materia).await;
    leer_guardado(dir.carpeta.join(&materia).join("ronda.json")).await.map(axum::Json)
}

async fn guardar_ronda(
    State(carpetas): Estado,
    dir: Estudiante,
    Path(materia): Path<String>,
    axum::Json(guardado): axum::Json<Guardado>,
) -> Result<StatusCode, Fallo> {
    leer_materia(&dir, &materia).await?;
    let ruta = dir.carpeta.join(&materia).join("ronda.json");
    let _cerrojo = carpetas.cerrojo(&dir, &materia).await;
    let gana = nucleo::gana(leer_guardado(ruta.clone()).await?, guardado);
    let texto = serde_json::to_vec(&gana).map_err(error_interno)?;
    escribir(ruta, texto).await?;
    Ok(StatusCode::NO_CONTENT)
}

type Notas = std::collections::BTreeMap<String, String>;

async fn leer_notas(State(carpetas): Estado, dir: Estudiante, Path(materia): Path<String>) -> Result<axum::Json<Notas>, Fallo> {
    leer_materia(&dir, &materia).await?;
    let _cerrojo = carpetas.cerrojo(&dir, &materia).await;
    leer_o(dir.carpeta.join(&materia).join("notas.json"), Notas::new()).await.map(axum::Json)
}

async fn anotar(
    State(carpetas): Estado,
    dir: Estudiante,
    Path(materia): Path<String>,
    axum::Json(nota): axum::Json<Nota>,
) -> Result<StatusCode, Fallo> {
    leer_materia(&dir, &materia).await?;
    let ruta = dir.carpeta.join(&materia).join("notas.json");
    let _cerrojo = carpetas.cerrojo(&dir, &materia).await;
    let mut notas = leer_o(ruta.clone(), Notas::new()).await?;
    if nota.texto.trim().is_empty() {
        notas.remove(&nota.id);
    } else {
        notas.insert(nota.id, nota.texto);
    }
    let texto = serde_json::to_vec_pretty(&notas).map_err(error_interno)?;
    escribir(ruta, texto).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn error_interno(e: impl std::fmt::Display) -> Fallo {
    Fallo::Interno(e.to_string())
}
