use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use base64::Engine;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::{Carpetas, Estado, Estudiante, Fallo, error_interno, escribir, leer_o};

const VALIDEZ: SignedDuration = SignedDuration::from_hours(7 * 24);

#[derive(Serialize, Deserialize)]
struct Llave {
    estudiante: String,
    email: String,
    materia: String,
    caduca: Timestamp,
}

type Llaves = BTreeMap<String, Llave>;

fn ruta(carpetas: &Carpetas) -> PathBuf {
    carpetas.raiz.join("llaves.json")
}

fn al_azar() -> std::io::Result<String> {
    let mut bytes = [0; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

pub(crate) async fn crear(State(carpetas): Estado, dir: Estudiante, Path(materia): Path<String>) -> Result<Json<String>, Fallo> {
    crate::leer_materia(&dir, &materia).await?;
    let estudiante = dir.carpeta.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let nueva = al_azar().map_err(error_interno)?;
    let ahora = Timestamp::now();
    let _cerrojo = carpetas.llaves.lock().await;
    let mut llaves: Llaves = leer_o(ruta(&carpetas), Llaves::new()).await?;
    llaves.retain(|_, l| l.caduca > ahora && (&l.estudiante, &l.materia) != (&estudiante, &materia));
    llaves.insert(nueva.clone(), Llave { estudiante, email: dir.email, materia, caduca: ahora + VALIDEZ });
    escribir(ruta(&carpetas), serde_json::to_string_pretty(&llaves).map_err(error_interno)?).await?;
    Ok(Json(nueva))
}

pub(crate) async fn abrir(carpetas: &Arc<Carpetas>, cabeceras: &HeaderMap) -> Result<(Estudiante, String), Fallo> {
    let no = || Fallo::Estado(StatusCode::UNAUTHORIZED);
    let llave =
        cabeceras.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).ok_or_else(no)?;
    let mut llaves: Llaves = leer_o(ruta(carpetas), Llaves::new()).await?;
    let llave = llaves.remove(llave).filter(|l| l.caduca > Timestamp::now()).ok_or_else(no)?;
    Ok((Estudiante { carpeta: carpetas.raiz.join(llave.estudiante), email: llave.email }, llave.materia))
}
