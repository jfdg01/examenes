use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use tsify::Tsify;

use crate::{Datos, Pagina, Respuesta, Resultado};

const DIAS: i64 = 28;
const ULTIMAS: usize = 5;
const MINIMO: usize = 2;
const FLOJOS: usize = 5;

#[derive(Serialize, Tsify, PartialEq, Debug)]
pub struct Dia {
    pub hace: u32,
    pub respuestas: u32,
    pub aciertos: u32,
}

#[derive(Serialize, Tsify, PartialEq, Debug)]
pub struct ConceptoFlojo {
    pub idea: String,
    pub respuestas: u32,
    pub aciertos: u32,
    pub pagina: Pagina,
}

#[derive(Serialize, Tsify)]
pub struct Progreso {
    pub dias: Vec<Dia>,
    pub flojos: Vec<ConceptoFlojo>,
}

pub fn progreso(d: &Datos, desfase_minutos: i32, ahora: i64) -> Progreso {
    let dia = |segundo: i64| (segundo - i64::from(desfase_minutos) * 60).div_euclid(86_400);
    let concepto_de: HashMap<&str, &str> = d.banco.iter().map(|q| (q.id.as_str(), q.concepto.as_str())).collect();
    let mut dias: Vec<Dia> = (0..DIAS as u32).rev().map(|hace| Dia { hace, respuestas: 0, aciertos: 0 }).collect();
    let mut por_concepto: BTreeMap<&str, Vec<&Respuesta>> = BTreeMap::new();
    for r in &d.historial {
        let Some(concepto) = concepto_de.get(r.id.as_str()) else { continue };
        por_concepto.entry(concepto).or_default().push(r);
        let hace = dia(ahora) - dia(r.ts.as_second());
        if let Some(del_dia) = dias.iter_mut().find(|x| i64::from(x.hace) == hace) {
            del_dia.respuestas += 1;
            del_dia.aciertos += u32::from(r.resultado == Resultado::Acierto);
        }
    }
    let mut flojos: Vec<ConceptoFlojo> = d
        .conceptos
        .iter()
        .filter_map(|c| {
            let mut suyas = por_concepto.remove(c.id.as_str())?;
            suyas.sort_by_key(|r| std::cmp::Reverse(r.ts));
            suyas.truncate(ULTIMAS);
            let aciertos = suyas.iter().filter(|r| r.resultado == Resultado::Acierto).count();
            (suyas.len() >= MINIMO && aciertos * 2 <= suyas.len()).then(|| ConceptoFlojo {
                idea: c.idea.clone(),
                respuestas: suyas.len() as u32,
                aciertos: aciertos as u32,
                pagina: Pagina::new(&c.fuente),
            })
        })
        .collect();
    flojos.sort_by_key(|c| (c.aciertos * 100 / c.respuestas, std::cmp::Reverse(c.respuestas)));
    flojos.truncate(FLOJOS);
    Progreso { dias, flojos }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{concepto, datos, pregunta, respuesta};

    const AHORA: i64 = 40 * 86_400 + 3600;

    #[test]
    fn un_dia_es_el_dia_local_del_estudiante() {
        let banco = [pregunta("a1", "a")];
        let d = datos(
            &banco,
            &[
                respuesta("a1", "1970-01-01T12:00:00Z", true),
                respuesta("a1", "1970-02-09T22:30:00Z", false),
                respuesta("a1", "1970-02-09T23:30:00Z", true),
                respuesta("borrada", "1970-02-10T00:30:00Z", true),
            ],
        );
        let con = |desfase| -> Vec<_> {
            let p = progreso(&d, desfase, AHORA);
            assert_eq!(p.dias.len(), 28);
            p.dias.iter().filter(|x| x.respuestas > 0).map(|x| (x.hace, x.respuestas, x.aciertos)).collect()
        };
        assert_eq!(con(0), [(1, 2, 1)]);
        assert_eq!(con(-60), [(1, 1, 0), (0, 1, 1)]);
    }

    #[test]
    fn un_concepto_flojo_falla_la_mitad_de_sus_ultimas_respuestas() {
        let banco = ["a", "b", "c", "d"].map(|c| pregunta(&format!("{c}1"), c));
        let serie = |id: &str, aciertos: &[bool]| -> Vec<Respuesta> {
            aciertos.iter().enumerate().map(|(k, &a)| respuesta(id, &format!("1970-02-01T00:0{k}:00Z"), a)).collect()
        };
        let historial = [
            serie("a1", &[true, false]),
            serie("b1", &[false, false]),
            serie("c1", &[false]),
            serie("d1", &[false, false, false, true, true, true]),
        ]
        .concat();
        let conceptos = ["a", "b", "c", "d"].map(|c| concepto(c, "T.pdf", 3)).to_vec();
        let p = progreso(&Datos { conceptos, ..datos(&banco, &historial) }, 0, AHORA);
        let flojos: Vec<_> = p.flojos.iter().map(|c| (c.idea.as_str(), c.aciertos, c.respuestas)).collect();
        assert_eq!(flojos, [("La idea de b.", 0, 2), ("La idea de a.", 1, 2)]);
        assert_eq!(p.flojos[0].pagina.pdf, "pdfs/T.pdf#page=3");
    }
}
