use std::collections::{HashMap, HashSet};

use serde::Serialize;
use tsify::Tsify;

use crate::{Azar, Datos, Paginas, Pregunta, PreguntaDeSesion, Respuesta, Resultado, de_la_ronda, estados};

const SEPARACION: usize = 3;
const ACIERTOS_PARA_SALIR: usize = 2;

pub fn falladas<'a>(banco: &'a [Pregunta], historial: &[Respuesta]) -> Vec<&'a Pregunta> {
    let mut ultimas: HashMap<&str, &Respuesta> = HashMap::new();
    for r in historial {
        let ultima = ultimas.entry(&r.id).or_insert(r);
        if r.ts >= ultima.ts {
            *ultima = r;
        }
    }
    let mut falladas: Vec<_> = banco
        .iter()
        .filter_map(|q| Some((q, *ultimas.get(q.id.as_str())?)))
        .filter(|(_, r)| r.resultado != Resultado::Acierto)
        .collect();
    falladas.sort_by_key(|(_, r)| (r.resultado == Resultado::Blanco, r.ts));
    falladas.into_iter().map(|(q, _)| q).collect()
}

pub fn repaso(d: &Datos, solo: Option<&[String]>, ahora: i64, azar: &mut Azar) -> Vec<PreguntaDeSesion> {
    let mut faltan = falladas(&d.banco, &d.historial);
    faltan.retain(|q| solo.is_none_or(|ids| ids.contains(&q.id)));
    let mut orden: Vec<&Pregunta> = vec![];
    while !faltan.is_empty() {
        let cerca: HashSet<&str> = orden.iter().rev().take(SEPARACION).map(|q| q.concepto.as_str()).collect();
        let k = faltan.iter().position(|q| !cerca.contains(q.concepto.as_str())).unwrap_or(0);
        orden.push(faltan.remove(k));
    }
    let estado = estados(&d.banco, &d.historial);
    let paginas = Paginas::new(&d.materia, &d.conceptos);
    orden.into_iter().map(|q| de_la_ronda(&d.materia, &paginas, q, &estado, ahora, azar)).collect()
}

#[derive(Serialize, Tsify)]
pub struct Vuelta {
    pub sitio: u32,
    pub pregunta: PreguntaDeSesion,
}

pub fn vuelta(
    d: &Datos,
    ids: &[String],
    resultados: &[Option<Resultado>],
    i: usize,
    ahora: i64,
    azar: &mut Azar,
) -> Option<Vuelta> {
    let id = ids.get(i)?;
    let q = d.banco.iter().find(|q| q.id == *id)?;
    let seguidos = ids
        .iter()
        .zip(resultados)
        .rev()
        .filter(|(otro, r)| *otro == id && r.is_some())
        .take_while(|(_, r)| **r == Some(Resultado::Acierto))
        .count();
    let es_la_ultima = i + 1 == ids.len();
    if seguidos >= ACIERTOS_PARA_SALIR || (seguidos > 0 && es_la_ultima) {
        return None;
    }
    let concepto = |id: &String| d.banco.iter().find(|q| q.id == *id).map(|q| q.concepto.as_str());
    let primero = (i + 1 + SEPARACION).min(ids.len());
    let sitio = (primero..=ids.len())
        .find(|&s| {
            let cerca = &ids[s.saturating_sub(SEPARACION).max(i + 1)..(s + SEPARACION).min(ids.len())];
            cerca.iter().all(|otro| concepto(otro) != Some(&q.concepto))
        })
        .unwrap_or(primero);
    let estado = estados(&d.banco, &d.historial);
    let paginas = Paginas::new(&d.materia, &d.conceptos);
    Some(Vuelta { sitio: sitio as u32, pregunta: de_la_ronda(&d.materia, &paginas, q, &estado, ahora, azar) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{datos, pregunta, respuesta};

    fn de(d: &Datos, solo: Option<&[String]>) -> Vec<String> {
        repaso(d, solo, 0, &mut Azar::new(1)).into_iter().map(|q| q.id).collect()
    }

    fn sitio(d: &Datos, ids: &[&str], resultados: &[Resultado]) -> Option<u32> {
        let ids: Vec<String> = ids.iter().map(|&i| i.into()).collect();
        let mut r: Vec<Option<Resultado>> = resultados.iter().map(|&r| Some(r)).collect();
        r.resize(ids.len(), None);
        vuelta(d, &ids, &r, resultados.len() - 1, 0, &mut Azar::new(1)).map(|v| v.sitio)
    }

    fn banco() -> Vec<Pregunta> {
        ["a", "b", "c", "d", "e", "f"].iter().map(|c| pregunta(&format!("{c}1"), c)).collect()
    }

    #[test]
    fn el_repaso_lleva_las_falladas_y_despues_las_en_blanco() {
        let mut en_blanco = respuesta("a1", "2026-01-01T10:00:00Z", false);
        en_blanco.resultado = Resultado::Blanco;
        let historial = [
            en_blanco,
            respuesta("d1", "2026-01-01T13:00:00Z", true),
            respuesta("b1", "2026-01-01T12:00:00Z", false),
            respuesta("c1", "2026-01-01T11:00:00Z", false),
            respuesta("d1", "2026-01-01T11:00:00Z", false),
        ];
        let d = datos(&banco(), &historial);
        assert_eq!(de(&d, None), ["c1", "b1", "a1"]);
        assert_eq!(de(&d, Some(&["a1".into(), "d1".into()])), ["a1"]);
    }

    #[test]
    fn dos_hermanas_falladas_van_separadas_por_3_preguntas() {
        let mut banco = banco();
        banco.insert(1, pregunta("a2", "a"));
        let historial: Vec<_> = banco.iter().map(|q| respuesta(&q.id, "2026-01-01T10:00:00Z", false)).collect();
        assert_eq!(de(&datos(&banco, &historial), None), ["a1", "b1", "c1", "d1", "a2", "e1", "f1"]);
        assert_eq!(de(&datos(&banco[..2], &historial), None), ["a1", "a2"]);
    }

    #[test]
    fn una_pregunta_vuelve_tras_otras_3_hasta_2_aciertos_seguidos() {
        use Resultado::{Acierto, Blanco, Fallo};
        let d = datos(&banco(), &[]);
        assert_eq!(sitio(&d, &["a1", "b1", "c1", "d1", "e1"], &[Fallo]), Some(4));
        assert_eq!(sitio(&d, &["a1", "b1", "c1", "d1", "e1"], &[Acierto]), Some(4));
        assert_eq!(sitio(&d, &["a1", "b1", "a1", "c1"], &[Acierto, Acierto, Acierto]), None);
        assert_eq!(sitio(&d, &["a1", "b1", "a1", "c1"], &[Acierto, Acierto, Fallo]), Some(4));
        assert_eq!(sitio(&d, &["a1", "b1", "a1", "c1", "a1", "d1"], &[Acierto, Acierto, Blanco, Acierto, Acierto]), Some(6));
    }

    #[test]
    fn la_ultima_de_la_cola_sale_con_un_acierto_y_vuelve_con_un_fallo() {
        let d = datos(&banco(), &[]);
        assert_eq!(sitio(&d, &["a1"], &[Resultado::Acierto]), None);
        assert_eq!(sitio(&d, &["a1"], &[Resultado::Fallo]), Some(1));
    }

    #[test]
    fn una_pregunta_que_vuelve_no_cae_junto_a_su_hermana_si_hay_otro_sitio() {
        let mut banco = banco();
        banco.push(pregunta("a2", "a"));
        let d = datos(&banco, &[]);
        assert_eq!(sitio(&d, &["a1", "b1", "c1", "d1", "a2", "e1", "f1", "b1"], &[Resultado::Fallo]), Some(8));
        assert_eq!(sitio(&d, &["a1", "b1", "c1", "a2"], &[Resultado::Fallo]), Some(4));
    }
}
