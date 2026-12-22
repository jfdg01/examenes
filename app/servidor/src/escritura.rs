use std::path::Path;

use banco::{Banco, Informe};
use serde_json::{Value, json};

use crate::{Cerrojo, Estudiante, Fallo, error_interno, escribir, leer_o, leer_si_existe};

pub(crate) struct Informes {
    antes: Informe,
    pub despues: Informe,
}

impl Informes {
    fn errores_nuevos(&self) -> Vec<String> {
        los_nuevos(&self.antes.errores, &self.despues.errores)
    }

    pub fn avisos_nuevos(&self) -> Vec<String> {
        los_nuevos(&self.antes.avisos, &self.despues.avisos)
    }
}

fn los_nuevos(antes: &[String], despues: &[String]) -> Vec<String> {
    despues.iter().filter(|texto| !antes.contains(texto)).cloned().collect()
}

pub(crate) async fn leer_el_banco(_cerrojo: &Cerrojo, carpeta: &Path) -> Result<Banco, Fallo> {
    let materia = leer_si_existe(carpeta.join("materia.json")).await?;
    let conceptos = leer_si_existe(carpeta.join("conceptos.json")).await?;
    Ok(Banco {
        materia: serde_json::from_slice(&materia).map_err(error_interno)?,
        conceptos: if conceptos.is_empty() { None } else { Some(serde_json::from_slice(&conceptos).map_err(error_interno)?) },
        preguntas: leer_o(carpeta.join("preguntas.json"), Vec::new()).await?,
        desarrollo: leer_o(carpeta.join("desarrollo.json"), Vec::new()).await?,
    })
}

struct Cambio {
    archivo: &'static str,
    texto: String,
    antes: Vec<Value>,
    despues: Vec<Value>,
}

fn cambio<T: serde::Serialize>(
    archivo: &'static str,
    antes: &[T],
    despues: &[T],
    contenido: &impl serde::Serialize,
) -> Result<Option<Cambio>, serde_json::Error> {
    let valores = |lista: &[T]| lista.iter().map(serde_json::to_value).collect::<Result<Vec<_>, _>>();
    let (antes, despues) = (valores(antes)?, valores(despues)?);
    if antes == despues {
        return Ok(None);
    }
    let distintos = |de: &[Value], otra: &[Value]| de.iter().filter(|v| !otra.contains(v)).cloned().collect();
    Ok(Some(Cambio {
        archivo,
        texto: serde_json::to_string_pretty(contenido)? + "\n",
        antes: distintos(&antes, &despues),
        despues: distintos(&despues, &antes),
    }))
}

fn cambios(antes: &Banco, despues: &Banco) -> Result<Vec<Cambio>, serde_json::Error> {
    let materia = std::slice::from_ref;
    let conceptos = |banco: &Banco| banco.conceptos.clone().unwrap_or_default();
    Ok([
        cambio("materia.json", materia(&antes.materia), materia(&despues.materia), &despues.materia)?,
        cambio("conceptos.json", &conceptos(antes), &conceptos(despues), &despues.conceptos)?,
        cambio("preguntas.json", &antes.preguntas, &despues.preguntas, &despues.preguntas)?,
        cambio("desarrollo.json", &antes.desarrollo, &despues.desarrollo, &despues.desarrollo)?,
    ]
    .into_iter()
    .flatten()
    .collect())
}

// ADR-0017
pub(crate) async fn guardar(
    _cerrojo: &Cerrojo,
    quien: &Estudiante,
    carpeta: &Path,
    herramienta: &str,
    antes: Banco,
    despues: Banco,
) -> Result<Informes, Fallo> {
    let en = carpeta.to_path_buf();
    let (informes, cambios) = tokio::task::spawn_blocking(move || {
        let informes = Informes { antes: banco::examinar_en(&en, &antes)?, despues: banco::examinar_en(&en, &despues)? };
        Ok::<_, String>((informes, cambios(&antes, &despues).map_err(|e| e.to_string())?))
    })
    .await
    .map_err(error_interno)?
    .map_err(error_interno)?;
    let errores = informes.errores_nuevos();
    if !errores.is_empty() {
        return Err(Fallo::Banco(Informe { errores, avisos: informes.avisos_nuevos() }));
    }
    let ts = jiff::Timestamp::now();
    for Cambio { archivo, texto, antes, despues } in cambios {
        let ruta = carpeta.join(archivo);
        let anterior = leer_si_existe(ruta.clone()).await?;
        if !anterior.is_empty() {
            let anteriores = carpeta.join("anteriores");
            tokio::fs::create_dir_all(&anteriores).await.map_err(error_interno)?;
            escribir(anteriores.join(format!("{ts}-{archivo}")), anterior).await?;
        }
        let linea = json!({
            "ts": ts,
            "quien": quien.email,
            "herramienta": herramienta,
            "archivo": archivo,
            "antes": antes,
            "despues": despues,
        });
        crate::anadir_lineas(&carpeta.join("registro.jsonl"), &format!("{linea}\n")).await?;
        escribir(ruta, texto).await?;
    }
    Ok(informes)
}
