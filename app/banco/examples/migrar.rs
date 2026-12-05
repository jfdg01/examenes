use std::process::ExitCode;

use nucleo::{Opcion, Pregunta};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vieja {
    id: String,
    concepto: String,
    apartado: String,
    pregunta: String,
    correcta: String,
    distractores: Vec<String>,
    explicacion: String,
}

fn migrar(v: Vieja) -> Result<Pregunta, String> {
    let lineas: Vec<&str> = v.explicacion.lines().collect();
    let [verdad, matices @ ..] = &lineas[..] else {
        return Err(format!("{}: sin explicación", v.id));
    };
    if matices.len() != v.distractores.len() {
        return Err(format!("{}: {} líneas ✗, y {} distractores", v.id, matices.len(), v.distractores.len()));
    }
    let correcta = verdad.strip_prefix("✓ ").ok_or_else(|| format!("{}: la primera línea no empieza por ✓", v.id))?;
    let matiz = |linea: &str| {
        let (_, resto) = linea.strip_prefix("✗ «")?.split_once("»: ")?;
        Some(resto.to_string())
    };
    let distractores = v
        .distractores
        .into_iter()
        .zip(matices)
        .map(|(texto, linea)| {
            let explicacion = matiz(linea).ok_or_else(|| format!("{}: una línea ✗ sin «clave»: {linea}", v.id))?;
            Ok(Opcion { texto, explicacion })
        })
        .collect::<Result<_, String>>()?;
    Ok(Pregunta {
        id: v.id,
        concepto: v.concepto,
        apartado: v.apartado,
        pregunta: v.pregunta,
        correcta: Opcion { texto: v.correcta, explicacion: correcta.into() },
        distractores,
    })
}

fn archivo(ruta: &str) -> Result<usize, String> {
    let texto = std::fs::read_to_string(ruta).map_err(|e| format!("{ruta}: {e}"))?;
    let viejas: Vec<Vieja> = serde_json::from_str(&texto).map_err(|e| format!("{ruta}: {e}"))?;
    let n = viejas.len();
    let nuevas = viejas.into_iter().map(migrar).collect::<Result<Vec<_>, _>>()?;
    let texto = serde_json::to_string_pretty(&nuevas).map_err(|e| e.to_string())? + "\n";
    std::fs::write(ruta, texto).map_err(|e| format!("{ruta}: {e}"))?;
    Ok(n)
}

fn main() -> ExitCode {
    for ruta in std::env::args().skip(1) {
        match archivo(&ruta) {
            Ok(n) => println!("{ruta}: {n} preguntas"),
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}
