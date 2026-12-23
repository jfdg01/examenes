use serde::Serialize;
use tsify::Tsify;

use crate::desarrollo;
use crate::{Datos, Estado, Pregunta, PreguntaDeDesarrollo, Prueba, Respuesta, TAMANO_SESION, estados};

const VENTANA: usize = 60;
const HITOS: [u32; 2] = [3, 10];
const SEGUNDOS_DE_UN_DIA: i64 = 86_400;
const HORA_DEL_EXAMEN: i64 = 8 * 3600;

#[derive(Serialize, Tsify, PartialEq, Debug)]
pub struct Tarjeta {
    pub sabes: u32,
    pub no_sabes: u32,
    pub sin_ver: u32,
    pub pronostico: Option<Pronostico>,
}

#[derive(Serialize, Tsify, PartialEq, Debug)]
pub struct Pronostico {
    pub hoy: u32,
    pub hitos: Vec<Hito>,
    pub faltan: Option<u32>,
}

#[derive(Serialize, Tsify, PartialEq, Debug)]
pub struct Hito {
    pub sesiones: u32,
    pub sabes: u32,
    pub probabilidad: u32,
}

#[derive(Serialize, Tsify, PartialEq, Debug)]
pub struct Ganado {
    pub antes: Tarjeta,
    pub despues: Tarjeta,
}

#[derive(Clone, Copy, Default)]
struct Reparto {
    acierto: f64,
    fallo: f64,
}

impl Reparto {
    // ADR-0008
    fn de(acierto: f64, penalizacion: f64) -> Reparto {
        let fallo = 1.0 - acierto;
        if acierto > penalizacion * fallo { Reparto { acierto, fallo } } else { Reparto::default() }
    }

    fn suma(self, otro: Reparto, veces: f64) -> Reparto {
        Reparto { acierto: self.acierto + otro.acierto * veces, fallo: self.fallo + otro.fallo * veces }
    }

    fn entre(self, n: usize) -> Reparto {
        Reparto::default().suma(self, 1.0 / n.max(1) as f64)
    }
}

// ADR-0008
fn acierto(estado: Option<&Estado>, momento: i64, sin_saberla: f64) -> f64 {
    match estado {
        Some(e) if !e.fallada => e.probabilidad(momento).max(sin_saberla),
        _ => sin_saberla,
    }
}

pub fn tarjeta(d: &Datos, banco: &[Pregunta], desarrollo: &[PreguntaDeDesarrollo], objetivo: f64, ahora: i64) -> Tarjeta {
    let estado = estados(banco, &d.historial);
    let retencion = d.materia.retencion;
    let sabe = |q: &Pregunta| estado.get(q.id.as_str()).is_some_and(|e| !e.vencida(ahora, retencion));
    let (sabidas, resto): (Vec<&Pregunta>, Vec<&Pregunta>) = banco.iter().partition(|q| sabe(q));
    let pronostico = d.materia.examen.prueba.map(|prueba| {
        let faltan = faltan(&prueba, ahora);
        let momento = faltan.map_or(ahora, |f| ahora.max((dia(ahora) + f as i64) * SEGUNDOS_DE_UN_DIA + HORA_DEL_EXAMEN));

        let azar = 1.0 / d.materia.examen.opciones as f64;
        let suma = |preguntas: &[&Pregunta]| {
            preguntas.iter().fold(Reparto::default(), |s, q| {
                s.suma(Reparto::de(acierto(estado.get(q.id.as_str()), momento, azar), prueba.penalizacion), 1.0)
            })
        };
        let (de_las_sabidas, del_resto) = (suma(&sabidas), suma(&resto));
        let estado = desarrollo::estados(desarrollo, &d.historial_de_desarrollo);
        let en_desarrollo = (!desarrollo.is_empty() && prueba.preguntas_desarrollo > 0).then(|| {
            desarrollo.iter().map(|q| acierto(estado.get(q.id.as_str()), momento, 0.0)).sum::<f64>() / desarrollo.len() as f64
        });

        let con = |ganadas: usize| {
            let test = de_las_sabidas
                .suma(de_las_sabidas.entre(sabidas.len()), ganadas as f64)
                .suma(del_resto.entre(resto.len()), (resto.len() - ganadas) as f64)
                .entre(banco.len());
            (100.0 * probabilidad(test, en_desarrollo, objetivo, &prueba)).round() as u32
        };
        let ritmo = ritmo(banco, &d.historial, sabidas.len(), retencion, ahora);
        let mut hitos: Vec<Hito> = HITOS
            .iter()
            .map(|&sesiones| (sesiones, ((ritmo * sesiones as f64) as usize).min(resto.len())))
            .filter(|&(_, ganadas)| ganadas > 0)
            .map(|(sesiones, ganadas)| Hito { sesiones, sabes: (sabidas.len() + ganadas) as u32, probabilidad: con(ganadas) })
            .collect();
        hitos.dedup_by_key(|h| h.sabes);
        Pronostico { hoy: con(0), hitos, faltan }
    });
    Tarjeta {
        sabes: sabidas.len() as u32,
        no_sabes: (estado.len() - sabidas.len()) as u32,
        sin_ver: (banco.len() - estado.len()) as u32,
        pronostico,
    }
}

pub fn ganado(mut d: Datos, respuestas: usize, objetivo: f64, ahora: i64) -> Ganado {
    let despues = tarjeta(&d, &d.banco, &d.desarrollo, objetivo, ahora);
    d.historial.sort_by_key(|r| r.ts);
    d.historial.truncate(d.historial.len().saturating_sub(respuestas));
    Ganado { antes: tarjeta(&d, &d.banco, &d.desarrollo, objetivo, ahora), despues }
}

fn dia(ahora: i64) -> i64 {
    ahora.div_euclid(SEGUNDOS_DE_UN_DIA)
}

pub(crate) fn faltan(prueba: &Prueba, ahora: i64) -> Option<u32> {
    let desde_1970 = prueba.fecha?.duration_since(jiff::civil::date(1970, 1, 1)).as_secs();
    u32::try_from(dia(desde_1970) - dia(ahora)).ok()
}

fn ritmo(banco: &[Pregunta], historial: &[Respuesta], sabes: usize, retencion: f64, ahora: i64) -> f64 {
    let mut ordenado = historial.to_vec();
    ordenado.sort_by_key(|r| r.ts);
    let ventana = ordenado.len().min(VENTANA);
    let antes = estados(banco, &ordenado[..ordenado.len() - ventana]).values().filter(|e| !e.vencida(ahora, retencion)).count();
    (sabes as f64 - antes as f64) * TAMANO_SESION as f64 / ventana.max(1) as f64
}

fn binomial(n: u32, k: u32, p: f64) -> f64 {
    let c = (0..k).fold(1.0, |c, i| c * (n - i) as f64 / (i + 1) as f64);
    c * p.powi(k as i32) * (1.0 - p).powi((n - k) as i32)
}

fn probabilidad(test: Reparto, desarrollo: Option<f64>, objetivo: f64, prueba: &Prueba) -> f64 {
    let sobre = prueba.pesos.test + prueba.pesos.desarrollo;
    let (preguntas, peso_del_test) =
        if desarrollo.is_some() { (prueba.preguntas_desarrollo, prueba.pesos.test) } else { (0, sobre) };
    let n = prueba.preguntas_test;
    let fallo = if test.fallo > 0.0 { (test.fallo / (1.0 - test.acierto)).min(1.0) } else { 0.0 };
    let mut total = 0.0;
    for d in 0..=preguntas {
        let del_desarrollo = prueba.pesos.desarrollo * d as f64 / preguntas.max(1) as f64;
        for a in 0..=n {
            for f in 0..=n - a {
                let del_test = peso_del_test * (a as f64 - prueba.penalizacion * f as f64) / n.max(1) as f64;
                if del_test + del_desarrollo >= objetivo / 10.0 * sobre - 1e-9 {
                    total += binomial(preguntas, d, desarrollo.unwrap_or(0.0))
                        * binomial(n, a, test.acierto)
                        * binomial(n - a, f, fallo);
                }
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desarrollo::tests::{banco_de as desarrollo_de, corregida};
    use crate::tests::{LN, PRUEBA, TRAS, banco_de, datos, historial_de};
    use crate::{Examen, Materia, NotaDeFsrs, Pesos};

    const DIA: i64 = SEGUNDOS_DE_UN_DIA;

    fn cerca(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} ≠ {b}");
    }

    fn con(prueba: Prueba) -> Materia {
        Materia { examen: Examen { prueba: Some(prueba), ..LN.examen }, ..LN }
    }

    fn de(d: &Datos, objetivo: f64, ahora: i64) -> Tarjeta {
        tarjeta(d, &d.banco, &d.desarrollo, objetivo, ahora)
    }

    fn hoy(d: &Datos, objetivo: f64, ahora: i64) -> u32 {
        de(d, objetivo, ahora).pronostico.unwrap().hoy
    }

    #[test]
    fn la_probabilidad_de_una_nota_cuenta_los_aciertos_menos_la_penalizacion_de_los_fallos() {
        let p = |acierto, fallo, objetivo| probabilidad(Reparto { acierto, fallo }, None, objetivo, &PRUEBA);
        cerca(p(1.0, 0.0, 5.0), 1.0);
        cerca(p(0.0, 0.0, 5.0), 0.0);
        cerca(p(0.5, 0.0, 5.0), 0.5880985260009766);
        cerca(p(0.625, 0.375, 5.0), 0.6828711582842681);
        cerca(p(0.25, 0.75, 5.0), 0.000935391579332645);
        cerca(p(0.625, 0.375, 7.5), 0.07904140886862707);
    }

    #[test]
    fn el_desarrollo_suma_con_su_peso() {
        let prueba = Prueba { preguntas_desarrollo: 5, pesos: Pesos { test: 5.0, desarrollo: 5.0 }, ..PRUEBA };
        let p = |test, desarrollo, objetivo| probabilidad(Reparto { acierto: test, fallo: 0.0 }, desarrollo, objetivo, &prueba);
        cerca(p(1.0, Some(0.0), 5.0), 1.0);
        cerca(p(1.0, Some(0.0), 5.5), 0.0);
        cerca(p(0.0, Some(1.0), 5.0), 1.0);
        cerca(p(1.0, Some(0.5), 6.0), 1.0 - 0.5f64.powi(5));
        cerca(p(1.0, None, 10.0), 1.0);
    }

    #[test]
    fn un_desarrollo_sin_ver_vale_cero_y_corregido_sube_la_nota() {
        let prueba = Prueba { preguntas_desarrollo: 1, pesos: Pesos { test: 5.0, desarrollo: 5.0 }, ..PRUEBA };
        let todas: Vec<_> = (0..20).map(|i| (i, true)).collect();
        let sin = Datos { materia: con(prueba), desarrollo: desarrollo_de(1), ..datos(&banco_de(20), &historial_de(&todas)) };
        assert_eq!(hoy(&sin, 6.0, TRAS), 0);
        let hecho = Datos { historial_de_desarrollo: corregida("d0", 0, NotaDeFsrs::Good, 0), ..sin };
        assert!(hoy(&hecho, 6.0, TRAS) > 90);
    }

    #[test]
    fn una_pregunta_que_el_azar_no_compensa_queda_en_blanco() {
        let r = Reparto::de(0.25, 0.25);
        cerca(r.acierto + r.fallo, 1.0);
        let r = Reparto::de(0.25, 0.5);
        cerca(r.acierto + r.fallo, 0.0);
    }

    #[test]
    fn una_fallada_y_una_sin_ver_aciertan_al_azar() {
        let sin_ver = datos(&banco_de(20), &[]);
        let falladas: Vec<_> = (0..20).map(|i| (i, false)).collect();
        assert_eq!(hoy(&sin_ver, 2.0, TRAS), hoy(&datos(&banco_de(20), &historial_de(&falladas)), 2.0, TRAS));
    }

    #[test]
    fn la_fecha_del_examen_descuenta_lo_que_olvidas_hasta_ese_dia() {
        let todas: Vec<_> = (0..20).map(|i| (i, true)).collect();
        let sin_fecha = datos(&banco_de(20), &historial_de(&todas));
        let el = |fecha: &str| Datos {
            materia: con(Prueba { fecha: Some(fecha.parse().unwrap()), ..PRUEBA }),
            banco: sin_fecha.banco.clone(),
            conceptos: vec![],
            historial: sin_fecha.historial.clone(),
            desarrollo: vec![],
            historial_de_desarrollo: vec![],
        };
        let futura = el("1970-04-01");
        assert!(hoy(&futura, 9.0, TRAS) < hoy(&sin_fecha, 9.0, TRAS));
        assert_eq!(de(&futura, 9.0, TRAS).pronostico.unwrap().faltan, Some(90));
        assert_eq!(de(&futura, 9.0, 90 * DIA + TRAS).pronostico.unwrap().faltan, Some(0));
        assert_eq!(de(&futura, 9.0, 91 * DIA), de(&sin_fecha, 9.0, 91 * DIA));
    }

    #[test]
    fn los_hitos_suman_el_ritmo_de_las_60_ultimas_respuestas() {
        let respuestas: Vec<_> = (0..50).map(|i| (i, true)).chain((0..50).map(|_| (0, true))).collect();
        let t = de(&datos(&banco_de(100), &historial_de(&respuestas)), 5.0, TRAS);
        let p = t.pronostico.unwrap();
        assert_eq!(t.sabes, 50);
        assert_eq!(p.hitos.iter().map(|h| (h.sesiones, h.sabes)).collect::<Vec<_>>(), [(3, 56), (10, 70)]);
        assert!(p.hoy < p.hitos[0].probabilidad && p.hitos[0].probabilidad < p.hitos[1].probabilidad);
    }

    #[test]
    fn un_hito_no_pasa_del_banco_ni_se_repite() {
        let respuestas: Vec<_> = (0..12).map(|i| (i, true)).collect();
        let t = de(&datos(&banco_de(20), &historial_de(&respuestas)), 5.0, TRAS);
        assert_eq!(t.pronostico.unwrap().hitos.iter().map(|h| (h.sesiones, h.sabes)).collect::<Vec<_>>(), [(3, 20)]);
    }

    #[test]
    fn sin_ritmo_o_con_todo_sabido_no_hay_hitos() {
        let todas: Vec<_> = (0..20).map(|i| (i, true)).collect();
        for respuestas in [vec![], vec![(0, false)], todas] {
            let t = de(&datos(&banco_de(20), &historial_de(&respuestas)), 5.0, TRAS);
            assert_eq!(t.pronostico.unwrap().hitos, []);
        }
    }

    #[test]
    fn lo_ganado_compara_con_el_historial_sin_las_respuestas_de_la_ronda() {
        let respuestas: Vec<_> = (0..14).map(|i| (i, i != 13)).collect();
        let g = ganado(datos(&banco_de(20), &historial_de(&respuestas)), 4, 5.0, TRAS);
        assert_eq!((g.antes.sabes, g.despues.sabes, g.despues.no_sabes), (10, 13, 1));
        assert!(g.antes.pronostico.unwrap().hoy < g.despues.pronostico.unwrap().hoy);
    }
}
