use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tsify::Tsify;

pub mod desarrollo;
pub mod repaso;
pub mod wasm;

#[derive(Deserialize, Serialize, Tsify, Clone)]
#[serde(deny_unknown_fields)]
pub struct Materia {
    pub titulo: String,
    #[tsify(type = "ExamenEscrito")]
    pub examen: Examen,
    pub retencion: f64,
    pub pdfs: std::collections::BTreeMap<String, Tema>,
    pub apartados: std::collections::BTreeMap<String, String>,
    // ADR-0010
    #[serde(default)]
    pub sin_pregunta: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    // ADR-0009
    #[serde(default)]
    pub congelado: bool,
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(try_from = "ExamenEscrito", into = "ExamenEscrito")]
pub struct Examen {
    pub opciones: u32,
    pub prueba: Option<Prueba>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Prueba {
    pub preguntas_test: u32,
    pub preguntas_desarrollo: u32,
    pub minutos: u32,
    pub penalizacion: f64,
    pub pesos: Pesos,
}

#[derive(Deserialize, Serialize, Tsify)]
#[serde(deny_unknown_fields)]
pub struct ExamenEscrito {
    #[serde(skip_serializing_if = "Option::is_none")]
    preguntas_test: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    preguntas_desarrollo: Option<u32>,
    opciones: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    minutos: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    penalizacion: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pesos: Option<Pesos>,
}

impl TryFrom<ExamenEscrito> for Examen {
    type Error = String;

    fn try_from(e: ExamenEscrito) -> Result<Examen, String> {
        let faltan: Vec<&str> = [
            ("preguntas_test", e.preguntas_test.is_none()),
            ("preguntas_desarrollo", e.preguntas_desarrollo.is_none()),
            ("minutos", e.minutos.is_none()),
            ("penalizacion", e.penalizacion.is_none()),
            ("pesos", e.pesos.is_none()),
        ]
        .into_iter()
        .filter_map(|(campo, falta)| falta.then_some(campo))
        .collect();
        let prueba = match (e.preguntas_test, e.preguntas_desarrollo, e.minutos, e.penalizacion, e.pesos) {
            (Some(preguntas_test), Some(preguntas_desarrollo), Some(minutos), Some(penalizacion), Some(pesos)) => {
                Some(Prueba { preguntas_test, preguntas_desarrollo, minutos, penalizacion, pesos })
            }
            (None, None, None, None, None) => None,
            _ => return Err(format!("al examen le falta `{}`: lleva todos sus campos, o solo `opciones`", faltan.join("`, `"))),
        };
        Ok(Examen { opciones: e.opciones, prueba })
    }
}

impl From<Examen> for ExamenEscrito {
    fn from(e: Examen) -> ExamenEscrito {
        ExamenEscrito {
            preguntas_test: e.prueba.map(|p| p.preguntas_test),
            preguntas_desarrollo: e.prueba.map(|p| p.preguntas_desarrollo),
            opciones: e.opciones,
            minutos: e.prueba.map(|p| p.minutos),
            penalizacion: e.prueba.map(|p| p.penalizacion),
            pesos: e.prueba.map(|p| p.pesos),
        }
    }
}

#[derive(Deserialize, Serialize, Tsify, Clone, Copy, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Pesos {
    pub test: f64,
    pub desarrollo: f64,
}

#[derive(Deserialize, Serialize, Tsify, Clone)]
#[serde(deny_unknown_fields)]
pub struct Tema {
    pub nombre: String,
    pub apartados: Vec<String>,
}

#[derive(Serialize, Tsify)]
pub struct MateriaDeLaLista {
    pub carpeta: String,
    pub titulo: String,
}

#[derive(Deserialize, Serialize, Tsify, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Pregunta {
    pub id: String,
    pub concepto: String,
    pub apartado: String,
    pub pregunta: String,
    pub correcta: Opcion,
    pub distractores: Vec<Opcion>,
}

#[derive(Deserialize, Serialize, Tsify, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Opcion {
    pub texto: String,
    pub explicacion: String,
}

#[derive(Deserialize, Serialize, Tsify, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Concepto {
    pub id: String,
    pub apartado: String,
    pub idea: String,
    pub fuente: Fuente,
}

#[derive(Deserialize, Serialize, Tsify, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Forma {
    Objeto,
    Proceso,
    Comparacion,
    CausaEfecto,
    Estructura,
    Propiedad,
    Clasificacion,
    Contramedida,
    Criterio,
}

#[derive(Deserialize, Serialize, Tsify, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct PreguntaDeDesarrollo {
    pub id: String,
    pub apartado: String,
    pub forma: Forma,
    pub enunciado: String,
    pub modelo: String,
    pub puntos: Vec<String>,
}

struct Paginas<'a> {
    materia: &'a Materia,
    de: std::collections::HashMap<&'a str, &'a Fuente>,
}

impl<'a> Paginas<'a> {
    fn new(materia: &'a Materia, conceptos: &'a [Concepto]) -> Paginas<'a> {
        Paginas { materia, de: conceptos.iter().map(|c| (c.id.as_str(), &c.fuente)).collect() }
    }

    fn de(&self, q: &Pregunta) -> Option<&'a Fuente> {
        self.de.get(q.concepto.as_str()).copied()
    }

    fn en_el_tema(&self, q: &Pregunta, pdf: &str) -> bool {
        self.materia.pdfs.get(pdf).is_some_and(|t| t.apartados.iter().any(|a| self.en(q, pdf, a)))
    }

    fn en(&self, q: &Pregunta, pdf: &str, apartado: &str) -> bool {
        q.apartado == apartado
            && match self.de(q) {
                Some(f) => f.pdf == pdf,
                None => self.materia.pdfs.get(pdf).is_some_and(|t| t.apartados.iter().any(|a| a == apartado)),
            }
    }
}

#[derive(Deserialize, Serialize, Tsify, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Fuente {
    pub pdf: String,
    pub pagina: u32,
}

#[derive(Deserialize, Serialize, Tsify, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Respuesta {
    pub id: String,
    #[tsify(type = "string")]
    pub ts: Timestamp,
    pub resultado: Resultado,
}

#[derive(Deserialize, Serialize, Tsify)]
#[serde(deny_unknown_fields)]
pub struct Nota {
    pub id: String,
    pub texto: String,
}

#[derive(Deserialize, Serialize, Tsify)]
pub struct Datos {
    pub materia: Materia,
    pub banco: Vec<Pregunta>,
    pub conceptos: Vec<Concepto>,
    pub desarrollo: Vec<PreguntaDeDesarrollo>,
    pub historial: Vec<Respuesta>,
    pub historial_de_desarrollo: Vec<desarrollo::LineaDeDesarrollo>,
}

// ADR-0004
static FSRS: std::sync::LazyLock<fsrs::FSRS> = std::sync::LazyLock::new(fsrs::FSRS::default);

const DIA: f32 = 86_400.0;
const OTRA_SESION: &str = "vuelve en la próxima sesión";

#[derive(Deserialize, Serialize, Tsify, Clone, Copy, PartialEq, Debug)]
pub enum NotaDeFsrs {
    Again,
    Hard,
    Good,
}

// ADR-0004
fn nota_de(resultado: Resultado) -> NotaDeFsrs {
    match resultado {
        Resultado::Acierto => NotaDeFsrs::Good,
        Resultado::Fallo | Resultado::Blanco => NotaDeFsrs::Again,
    }
}

#[derive(Clone, Copy, Debug)]
struct Estado {
    memoria: fsrs::MemoryState,
    ultima: i64,
    fallada: bool,
}

impl Estado {
    fn tras(antes: Option<Estado>, nota: NotaDeFsrs, t: i64) -> Estado {
        // ADR-0004
        let siguientes = FSRS
            .next_states_with_elapsed_days(antes.map(|e| e.memoria), 0.9, antes.map_or(0.0, |e| e.dias_hasta(t)))
            .expect("con los parámetros por defecto, FSRS da siempre una memoria finita");
        let siguiente = match nota {
            NotaDeFsrs::Good => siguientes.good,
            NotaDeFsrs::Hard => siguientes.hard,
            NotaDeFsrs::Again => siguientes.again,
        };
        Estado { memoria: siguiente.memory, ultima: t, fallada: nota == NotaDeFsrs::Again }
    }

    fn dias_hasta(&self, t: i64) -> f32 {
        t.saturating_sub(self.ultima).max(0) as f32 / DIA
    }

    fn probabilidad(&self, ahora: i64) -> f64 {
        FSRS.current_retrievability(self.memoria, self.dias_hasta(ahora)) as f64
    }

    // ADR-0004
    fn vencida(&self, ahora: i64, retencion: f64) -> bool {
        self.fallada || self.probabilidad(ahora) < retencion
    }

    fn vuelve(&self, ahora: i64, retencion: f64) -> String {
        let vence = self.ultima as f64 + FSRS.interval_at_retrievability(self.memoria, retencion as f32) as f64 * DIA as f64;
        let horas = ((vence - ahora as f64) / 3600.0).round();
        if self.vencida(ahora, retencion) || horas < 1.0 {
            return OTRA_SESION.into();
        }
        match (horas, (horas / 24.0).round()) {
            (1.0, _) => "vuelve en 1 hora".into(),
            (h, _) if h < 24.0 => format!("vuelve en {h} horas"),
            (_, 1.0) => "vuelve en 1 día".into(),
            (_, d) => format!("vuelve en {d} días"),
        }
    }
}

fn en_porcentaje(estado: Option<&Estado>, ahora: i64) -> String {
    estado.map_or("sin ver".into(), |e| format!("{} %", (100.0 * e.probabilidad(ahora)).round()))
}

#[derive(Serialize, Tsify, PartialEq, Debug)]
pub struct Correccion {
    pub respuesta: Respuesta,
    pub vuelve: String,
}

pub fn corregir(q: &PreguntaDeSesion, opcion: Option<u32>, ahora: Timestamp) -> Correccion {
    let resultado = match opcion {
        None => Resultado::Blanco,
        Some(o) if o == q.correcta => Resultado::Acierto,
        Some(_) => Resultado::Fallo,
    };
    Correccion {
        vuelve: match resultado {
            Resultado::Acierto => &q.vuelve_tras_acierto,
            Resultado::Fallo | Resultado::Blanco => &q.vuelve_tras_fallo,
        }
        .clone(),
        respuesta: Respuesta { id: q.id.clone(), ts: ahora, resultado },
    }
}

pub fn restante(limite: f64, ahora: f64) -> u32 {
    ((limite - ahora) / 1000.0).round().max(0.0) as u32
}

type Estados<'a> = std::collections::HashMap<&'a str, Estado>;

fn estados<'a>(banco: &'a [Pregunta], historial: &[Respuesta]) -> Estados<'a> {
    recorrer(banco, historial, |_, _| {})
}

fn recorrer<'a>(
    banco: &'a [Pregunta],
    historial: &[Respuesta],
    mut en_cada: impl FnMut(Option<Estado>, &Respuesta),
) -> Estados<'a> {
    let ids: std::collections::HashSet<&str> = banco.iter().map(|q| q.id.as_str()).collect();
    let mut ordenado: Vec<&Respuesta> = historial.iter().collect();
    ordenado.sort_by_key(|r| r.ts);
    let mut estado = Estados::new();
    for r in ordenado {
        let Some(&id) = ids.get(r.id.as_str()) else {
            continue;
        };
        let antes = estado.get(id).copied();
        en_cada(antes, r);
        estado.insert(id, Estado::tras(antes, nota_de(r.resultado), r.ts.as_second()));
    }
    estado
}

#[derive(Serialize, Tsify, PartialEq, Debug)]
#[serde(tag = "estado")]
pub enum Inicio {
    BancoVacio {
        titulo: String,
    },
    Listo {
        titulo: String,
        sesion: u32,
        simulacro: Option<u32>,
        falladas: u32,
        tarjeta: Tarjeta,
        temas: Vec<TemaDelInicio>,
        parte: Option<String>,
    },
}

#[derive(Deserialize, Serialize, Tsify, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Par {
    pub pdf: String,
    pub apartado: String,
}

#[derive(Serialize, Tsify, PartialEq, Debug)]
pub struct TemaDelInicio {
    pub pdf: String,
    pub nombre: String,
    pub preguntas: u32,
    pub sabes: u32,
    pub apartados: Vec<ApartadoDelInicio>,
}

#[derive(Serialize, Tsify, PartialEq, Debug)]
pub struct ApartadoDelInicio {
    pub apartado: String,
    pub nombre: String,
    pub preguntas: u32,
    pub sabes: u32,
    pub marcado: bool,
}

pub fn de_la_seleccion(
    materia: &Materia,
    banco: &[Pregunta],
    conceptos: &[Concepto],
    seleccion: Option<&[Par]>,
) -> Vec<Pregunta> {
    let paginas = Paginas::new(materia, conceptos);
    banco.iter().filter(|q| seleccion.is_none_or(|s| s.iter().any(|p| paginas.en(q, &p.pdf, &p.apartado)))).cloned().collect()
}

fn marcado(seleccion: Option<&[Par]>, pdf: &str, apartado: &str) -> bool {
    seleccion.is_none_or(|s| s.iter().any(|p| p.pdf == pdf && p.apartado == apartado))
}

fn distintos(banco: &[Pregunta]) -> u32 {
    banco.iter().map(|q| q.concepto.as_str()).collect::<std::collections::HashSet<_>>().len() as u32
}

#[derive(Serialize, Tsify)]
#[serde(tag = "estado")]
pub enum Ronda {
    Inicio,
    Pregunta { contestada: bool },
    Final,
}

pub fn inicio(
    materia: &Materia,
    banco: &[Pregunta],
    conceptos: &[Concepto],
    historial: &[Respuesta],
    seleccion: Option<&[Par]>,
    objetivo: f64,
    ahora: i64,
) -> Inicio {
    let titulo = materia.titulo.clone();
    if banco.is_empty() {
        return Inicio::BancoVacio { titulo };
    }
    let estado = estados(banco, historial);
    let sabe = |q: &&Pregunta| estado.get(q.id.as_str()).is_some_and(|e| !e.vencida(ahora, materia.retencion));
    let paginas = Paginas::new(materia, conceptos);
    let temas: Vec<TemaDelInicio> = materia
        .pdfs
        .iter()
        .map(|(pdf, tema)| TemaDelInicio {
            pdf: pdf.clone(),
            nombre: tema.nombre.clone(),
            preguntas: banco.iter().filter(|q| paginas.en_el_tema(q, pdf)).count() as u32,
            sabes: banco.iter().filter(|q| paginas.en_el_tema(q, pdf)).filter(sabe).count() as u32,
            apartados: tema
                .apartados
                .iter()
                .map(|a| ApartadoDelInicio {
                    apartado: a.clone(),
                    nombre: materia.apartados.get(a).unwrap_or(a).clone(),
                    preguntas: banco.iter().filter(|q| paginas.en(q, pdf, a)).count() as u32,
                    sabes: banco.iter().filter(|q| paginas.en(q, pdf, a)).filter(sabe).count() as u32,
                    marcado: marcado(seleccion, pdf, a),
                })
                .collect(),
        })
        .collect();
    let con = temas.iter().filter(|t| t.apartados.iter().any(|a| a.marcado)).count();
    let parte = temas
        .iter()
        .any(|t| t.apartados.iter().any(|a| !a.marcado))
        .then(|| format!("Solo se muestran {con} de {} temas", temas.len()));
    let banco = de_la_seleccion(materia, banco, conceptos, seleccion);
    let tarjeta = tarjeta(materia, &banco, historial, objetivo, ahora);
    let sesion = distintos(&banco).min(TAMANO_SESION as u32);
    let simulacro = materia.examen.prueba.map(|p| p.preguntas_test.min(banco.len() as u32));
    let falladas = repaso::falladas(&banco, historial).len() as u32;
    Inicio::Listo { titulo, sesion, simulacro, falladas, tarjeta, temas, parte }
}

const TAMANO_SESION: usize = 12;

pub struct Azar(u64);

impl Azar {
    pub fn new(semilla: u64) -> Azar {
        Azar(semilla)
    }

    fn hasta(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    fn barajar<T>(&mut self, lista: &mut [T]) {
        for i in (1..lista.len()).rev() {
            lista.swap(i, self.hasta(i + 1));
        }
    }
}

#[derive(Serialize, Deserialize, Tsify, Clone)]
pub struct PreguntaDeSesion {
    pub id: String,
    pub apartado: String,
    pub concepto: String,
    pub pregunta: String,
    pub opciones: Vec<Opcion>,
    pub correcta: u32,
    pub probabilidad: String,
    pub vuelve: String,
    pub vuelve_tras_acierto: String,
    pub vuelve_tras_fallo: String,
    pub pagina: Option<Pagina>,
    pub copiar: String,
}

#[derive(Serialize, Deserialize, Tsify, Clone, PartialEq, Debug)]
pub struct Pagina {
    pub fuente: String,
    pub numero: u32,
    pub imagen: String,
    pub pdf: String,
}

impl Pagina {
    fn new(f: &Fuente) -> Pagina {
        Pagina {
            fuente: format!("{} · pág. {}", f.pdf, f.pagina),
            numero: f.pagina,
            imagen: format!("paginas/{}-{}.webp", f.pdf.strip_suffix(".pdf").unwrap_or(&f.pdf), f.pagina),
            pdf: format!("pdfs/{}#page={}", f.pdf, f.pagina),
        }
    }
}

pub fn sesion(
    materia: &Materia,
    banco: &[Pregunta],
    conceptos: &[Concepto],
    historial: &[Respuesta],
    ahora: i64,
    azar: &mut Azar,
) -> Vec<PreguntaDeSesion> {
    let estado = estados(banco, historial);
    let vistos: std::collections::HashSet<&str> =
        banco.iter().filter(|q| estado.contains_key(q.id.as_str())).map(|q| q.concepto.as_str()).collect();
    let mut orden: Vec<&Pregunta> = banco.iter().collect();
    azar.barajar(&mut orden);
    let clave = |q: &Pregunta| match estado.get(q.id.as_str()) {
        Some(e) if e.fallada => (0, e.ultima as f64),
        Some(e) if e.vencida(ahora, materia.retencion) => (1, e.probabilidad(ahora)),
        None if vistos.contains(q.concepto.as_str()) => (2, 0.0),
        None => (3, 0.0),
        Some(e) => (4, e.probabilidad(ahora)),
    };
    let mut orden: Vec<((u8, f64), &Pregunta)> = orden.into_iter().map(|q| (clave(q), q)).collect();
    orden.sort_by(|(a, _), (b, _)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut usados = std::collections::HashSet::new();
    let mut elegidas: Vec<&Pregunta> =
        orden.into_iter().map(|(_, q)| q).filter(|q| usados.insert(q.concepto.as_str())).take(TAMANO_SESION).collect();
    azar.barajar(&mut elegidas);
    let paginas = Paginas::new(materia, conceptos);
    elegidas.into_iter().map(|q| de_la_ronda(materia, &paginas, q, &estado, ahora, azar)).collect()
}

fn de_la_ronda(
    materia: &Materia,
    paginas: &Paginas,
    q: &Pregunta,
    estado: &Estados,
    ahora: i64,
    azar: &mut Azar,
) -> PreguntaDeSesion {
    let antes = estado.get(q.id.as_str()).copied();
    let vuelve_tras = |resultado| Estado::tras(antes, nota_de(resultado), ahora).vuelve(ahora, materia.retencion);
    let mut opciones: Vec<Opcion> = std::iter::once(&q.correcta).chain(&q.distractores).cloned().collect();
    azar.barajar(&mut opciones);
    PreguntaDeSesion {
        id: q.id.clone(),
        apartado: materia.apartados.get(&q.apartado).unwrap_or(&q.apartado).clone(),
        concepto: q.concepto.clone(),
        pregunta: q.pregunta.clone(),
        correcta: opciones.iter().position(|o| *o == q.correcta).unwrap() as u32,
        copiar: para_copiar(&q.pregunta, &opciones),
        opciones,
        probabilidad: en_porcentaje(antes.as_ref(), ahora),
        vuelve: antes.map_or(OTRA_SESION.into(), |e| e.vuelve(ahora, materia.retencion)),
        vuelve_tras_acierto: vuelve_tras(Resultado::Acierto),
        vuelve_tras_fallo: vuelve_tras(Resultado::Fallo),
        pagina: paginas.de(q).map(Pagina::new),
    }
}

fn para_copiar(pregunta: &str, opciones: &[Opcion]) -> String {
    std::iter::once(format!("{pregunta}\n"))
        .chain(opciones.iter().zip('A'..).map(|(o, letra)| format!("{letra}) {}", o.texto)))
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Deserialize, Tsify)]
#[serde(deny_unknown_fields)]
pub struct Edicion {
    pub pregunta: String,
    pub opciones: Vec<Opcion>,
}

#[derive(Serialize, Tsify)]
pub struct Editada {
    pub banco: Pregunta,
    pub ronda: PreguntaDeSesion,
}

pub fn editar(banco: &[Pregunta], q: &PreguntaDeSesion, e: &Edicion) -> Option<Editada> {
    let original = banco.iter().find(|b| b.id == q.id)?;
    if e.opciones.len() != q.opciones.len() {
        return None;
    }
    let nueva = |vieja: &Opcion| Some(e.opciones[q.opciones.iter().position(|o| o.texto == vieja.texto)?].clone());
    let editada = Pregunta {
        pregunta: e.pregunta.clone(),
        correcta: nueva(&original.correcta)?,
        distractores: original.distractores.iter().map(nueva).collect::<Option<_>>()?,
        ..original.clone()
    };
    let ronda = PreguntaDeSesion {
        pregunta: e.pregunta.clone(),
        opciones: e.opciones.clone(),
        copiar: para_copiar(&e.pregunta, &e.opciones),
        ..q.clone()
    };
    Some(Editada { banco: editada, ronda })
}

#[derive(Serialize, Tsify)]
pub struct Simulacro {
    pub segundos: u32,
    pub desarrollo: Vec<desarrollo::PreguntaDeDesarrolloDeSesion>,
    pub preguntas: Vec<PreguntaDeSesion>,
}

pub fn simulacro(d: &Datos, ahora: i64, azar: &mut Azar) -> Option<Simulacro> {
    let materia = &d.materia;
    let prueba = materia.examen.prueba?;
    let desarrollo = desarrollo::al_azar(
        materia,
        &d.desarrollo,
        &d.conceptos,
        &d.historial_de_desarrollo,
        prueba.preguntas_desarrollo as usize,
        ahora,
        azar,
    );
    let estado = estados(&d.banco, &d.historial);
    let mut barajado: Vec<&Pregunta> = d.banco.iter().collect();
    azar.barajar(&mut barajado);
    let mut usados = std::collections::HashSet::new();
    let (mut elegidas, hermanas): (Vec<&Pregunta>, Vec<&Pregunta>) =
        barajado.into_iter().partition(|q| usados.insert(q.concepto.as_str()));
    elegidas.extend(hermanas);
    elegidas.truncate(prueba.preguntas_test as usize);
    azar.barajar(&mut elegidas);
    let paginas = Paginas::new(materia, &d.conceptos);
    Some(Simulacro {
        segundos: prueba.minutos.saturating_mul(60),
        desarrollo,
        preguntas: elegidas.into_iter().map(|q| de_la_ronda(materia, &paginas, q, &estado, ahora, azar)).collect(),
    })
}

#[derive(Deserialize, Serialize, Tsify, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Guardado {
    #[tsify(type = "string")]
    pub guardada: Timestamp,
    pub ronda: Option<RondaGuardada>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seleccion: Option<Vec<Par>>,
}

#[derive(Deserialize, Serialize, Tsify, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct RondaGuardada {
    pub ids: Vec<String>,
    pub resultados: Vec<Option<Resultado>>,
    pub respuestas: Vec<Respuesta>,
    pub simulacro: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repaso: bool,
    pub limite: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desarrollo: Option<desarrollo::RondaDeDesarrollo>,
}

pub fn gana(a: Guardado, b: Guardado) -> Guardado {
    if b.guardada > a.guardada { b } else { a }
}

pub fn unir(a: &[Respuesta], b: &[Respuesta]) -> Vec<Respuesta> {
    let mut vistas = std::collections::HashSet::new();
    let mut u: Vec<Respuesta> = a.iter().chain(b).filter(|r| vistas.insert((&r.id, &r.ts))).cloned().collect();
    u.sort_by_key(|r| r.ts);
    u
}

pub fn largo_entero(texto: &[u8]) -> usize {
    texto.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1)
}

pub fn lineas_enteras(texto: &[u8]) -> impl Iterator<Item = &[u8]> {
    texto[..largo_entero(texto)].split(|&b| b == b'\n').filter(|linea| !linea.trim_ascii().is_empty())
}

#[derive(Serialize, Tsify)]
pub struct RondaAMedias {
    pub preguntas: Vec<PreguntaDeSesion>,
    pub resultados: Vec<Option<Resultado>>,
    pub respuestas: Vec<Respuesta>,
    pub simulacro: bool,
    pub repaso: bool,
    pub limite: Option<u64>,
    pub desarrollo: Vec<desarrollo::PreguntaDeDesarrolloDeSesion>,
    pub textos: Vec<String>,
}

pub fn restaurar(d: &Datos, guardado: &Guardado, ahora: i64, azar: &mut Azar) -> Option<RondaAMedias> {
    let r = guardado.ronda.as_ref()?;
    if (r.desarrollo.is_some() && !r.simulacro) || (r.simulacro && d.materia.examen.prueba.is_none()) {
        return None;
    }
    let estado = estados(&d.banco, &d.historial);
    let paginas = Paginas::new(&d.materia, &d.conceptos);
    let preguntas: Vec<_> = r
        .ids
        .iter()
        .map(|id| Some(de_la_ronda(&d.materia, &paginas, d.banco.iter().find(|q| q.id == *id)?, &estado, ahora, azar)))
        .collect::<Option<_>>()?;
    if r.resultados.len() > preguntas.len() {
        return None;
    }
    let mut resultados = r.resultados.clone();
    resultados.resize(preguntas.len(), None);
    let (desarrollo, textos) = match &r.desarrollo {
        Some(rd) => desarrollo::de_la_ronda_guardada(d, rd, ahora)?,
        None => (vec![], vec![]),
    };
    Some(RondaAMedias {
        preguntas,
        resultados,
        respuestas: r.respuestas.clone(),
        simulacro: r.simulacro,
        repaso: r.repaso,
        limite: r.limite,
        desarrollo,
        textos,
    })
}

#[derive(Deserialize, Serialize, Tsify, Clone, Copy, PartialEq, Debug)]
pub enum Resultado {
    Acierto,
    Fallo,
    Blanco,
}

#[derive(Deserialize, Serialize, Tsify)]
pub struct Cierre {
    pub preguntas: u32,
    pub resultados: Vec<Resultado>,
    #[serde(default)]
    pub desarrollo: Vec<Option<NotaDeFsrs>>,
}

#[derive(Serialize, Tsify, PartialEq, Debug)]
pub struct Parte {
    pub nota: Option<String>,
    pub sobre: String,
}

#[derive(Serialize, Tsify, PartialEq, Debug)]
pub struct NotaDelSimulacro {
    pub aciertos: u32,
    pub fallos: u32,
    pub en_blanco: u32,
    pub test: Parte,
    pub desarrollo: Option<Parte>,
    pub total: Option<Parte>,
}

fn decimal(x: f64) -> String {
    let x = format!("{:.2}", (x * 100.0).round() / 100.0);
    x.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

pub fn nota_del_simulacro(cierre: &Cierre, prueba: &Prueba) -> NotaDelSimulacro {
    let cuenta = |r| cierre.resultados.iter().filter(|&&x| x == r).count() as u32;
    let (aciertos, fallos) = (cuenta(Resultado::Acierto), cuenta(Resultado::Fallo));
    let peso_del_test =
        if cierre.desarrollo.is_empty() { prueba.pesos.test + prueba.pesos.desarrollo } else { prueba.pesos.test };
    let test = (aciertos as f64 - prueba.penalizacion * fallos as f64) / cierre.preguntas.max(1) as f64 * peso_del_test;
    let desarrollo = (!cierre.desarrollo.is_empty()).then(|| {
        let por_pregunta = prueba.pesos.desarrollo / cierre.desarrollo.len() as f64;
        cierre
            .desarrollo
            .iter()
            .map(|n| {
                n.map(|n| match n {
                    NotaDeFsrs::Again => 0.0,
                    NotaDeFsrs::Hard => por_pregunta / 2.0,
                    NotaDeFsrs::Good => por_pregunta,
                })
            })
            .sum::<Option<f64>>()
    });
    NotaDelSimulacro {
        aciertos,
        fallos,
        en_blanco: cierre.preguntas.saturating_sub(aciertos + fallos),
        test: Parte { nota: Some(decimal(test)), sobre: decimal(peso_del_test) },
        desarrollo: desarrollo.map(|d| Parte { nota: d.map(decimal), sobre: decimal(prueba.pesos.desarrollo) }),
        total: desarrollo
            .map(|d| Parte { nota: d.map(|d| decimal(test + d)), sobre: decimal(prueba.pesos.test + prueba.pesos.desarrollo) }),
    }
}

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
    pub meta: u32,
    pub sesiones: String,
}

pub fn tarjeta(materia: &Materia, banco: &[Pregunta], historial: &[Respuesta], objetivo: f64, ahora: i64) -> Tarjeta {
    let (sabes, no_sabes, sin_ver) = cuenta(materia, banco, historial, ahora);
    let pronostico = materia.examen.prueba.map(|prueba| {
        let n = sabes + no_sabes + sin_ver;
        let total = n.max(1) as f64;
        let tasa = acierto_en_lo_que_no_sabes(materia, banco, historial, no_sabes, sin_ver);
        let p = |s: u32, acierto| probabilidad(s as f64 / total, acierto, objetivo, &prueba);
        let mut meta = sabes;
        while meta < n && p(meta, None).max(p(meta, Some(tasa))) < META {
            meta += 1;
        }
        let hoy = p(sabes, None).max(p(sabes, Some(tasa)));
        Pronostico {
            hoy: (100.0 * hoy).round() as u32,
            meta,
            sesiones: sesiones(materia, banco, historial, sabes, meta - sabes, ahora),
        }
    });
    Tarjeta { sabes, no_sabes, sin_ver, pronostico }
}

fn sesiones(materia: &Materia, banco: &[Pregunta], historial: &[Respuesta], sabes: u32, faltan: u32, ahora: i64) -> String {
    if faltan == 0 {
        return "✓".into();
    }
    let mut ordenado = historial.to_vec();
    ordenado.sort_by_key(|r| r.ts);
    let antes = cuenta(materia, banco, &ordenado[..ordenado.len().saturating_sub(VENTANA)], ahora).0;
    let sesiones_de_la_ventana =
        if historial.is_empty() { 1.0 } else { historial.len().min(VENTANA) as f64 / TAMANO_SESION as f64 };
    let ritmo = (sabes as f64 - antes as f64) / sesiones_de_la_ventana;
    if ritmo <= 0.0 {
        return "? sesiones".into();
    }
    match (faltan as f64 / ritmo).ceil() {
        1.0 => "≈1 sesión".into(),
        n => format!("≈{n} sesiones"),
    }
}

// ADR-0008
fn acierto_en_lo_que_no_sabes(
    materia: &Materia,
    banco: &[Pregunta],
    historial: &[Respuesta],
    no_sabes: u32,
    sin_ver: u32,
) -> f64 {
    let a_ciegas = 1.0 / materia.examen.opciones as f64;
    let (mut vencidas, mut aciertos) = (0, 0);
    recorrer(banco, historial, |antes, r| {
        if r.resultado != Resultado::Blanco && antes.is_some_and(|e| e.vencida(r.ts.as_second(), materia.retencion)) {
            vencidas += 1;
            aciertos += (r.resultado == Resultado::Acierto) as u32;
        }
    });
    let en_vencidas = if vencidas == 0 { a_ciegas } else { aciertos as f64 / vencidas as f64 };
    (no_sabes as f64 * en_vencidas + sin_ver as f64 * a_ciegas) / (no_sabes + sin_ver).max(1) as f64
}

const META: f64 = 0.95;
const VENTANA: usize = 60;

fn cuenta(materia: &Materia, banco: &[Pregunta], historial: &[Respuesta], ahora: i64) -> (u32, u32, u32) {
    let estado = estados(banco, historial);
    let sabes = estado.values().filter(|e| !e.vencida(ahora, materia.retencion)).count();
    (sabes as u32, (estado.len() - sabes) as u32, (banco.len() - estado.len()) as u32)
}

fn binomial(n: u32, k: u32, p: f64) -> f64 {
    let c = (0..k).fold(1.0, |c, i| c * (n - i) as f64 / (i + 1) as f64);
    c * p.powi(k as i32) * (1.0 - p).powi((n - k) as i32)
}

fn probabilidad(sabes: f64, acierto: Option<f64>, objetivo: f64, prueba: &Prueba) -> f64 {
    let n = prueba.preguntas_test;
    let netos = objetivo * n as f64 / 10.0;
    let mut total = 0.0;
    for k in 0..=n {
        let resto = n - k;
        match acierto {
            None if k as f64 >= netos => total += binomial(n, k, sabes),
            None => {}
            Some(p) => {
                for a in 0..=resto {
                    if (k + a) as f64 - prueba.penalizacion * (resto - a) as f64 >= netos {
                        total += binomial(n, k, sabes) * binomial(resto, a, p);
                    }
                }
            }
        }
    }
    total
}

#[derive(Deserialize, Serialize, Tsify, Clone, Copy, PartialEq, Debug)]
pub struct Columnas {
    pub l: f64,
    pub s: f64,
    pub r: f64,
}

impl Default for Columnas {
    fn default() -> Self {
        Columnas { l: 0.08, s: 0.5, r: 0.92 }
    }
}

#[derive(Deserialize, Serialize, Tsify, Clone, Copy)]
pub enum Tirador {
    L,
    S,
    R,
}

const COLUMNA_MINIMA: f64 = 0.15;

pub fn mover(c: Columnas, tirador: Tirador, x: f64) -> Columnas {
    match tirador {
        Tirador::L => Columnas { l: x.clamp(0.0, c.s - COLUMNA_MINIMA), ..c },
        Tirador::S => Columnas { s: x.clamp(c.l + COLUMNA_MINIMA, c.r - COLUMNA_MINIMA), ..c },
        Tirador::R => Columnas { r: x.clamp(c.s + COLUMNA_MINIMA, 1.0), ..c },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lineas_enteras_deja_fuera_el_ultimo_trozo_sin_salto() {
        let lineas: Vec<&[u8]> = lineas_enteras(b"{\"a\":1}\n\n{\"b\":2}\n{\"c").collect();
        assert_eq!(lineas, [&b"{\"a\":1}"[..], b"{\"b\":2}"]);
        assert_eq!(lineas_enteras(b"{\"c").count(), 0);
    }

    const PRUEBA: Prueba = Prueba {
        preguntas_test: 20,
        preguntas_desarrollo: 0,
        minutos: 25,
        penalizacion: 0.25,
        pesos: Pesos { test: 10.0, desarrollo: 0.0 },
    };

    const LN: Materia = Materia {
        titulo: String::new(),
        examen: Examen { opciones: 4, prueba: Some(PRUEBA) },
        retencion: 0.9,
        pdfs: std::collections::BTreeMap::new(),
        sin_pregunta: std::collections::BTreeMap::new(),
        apartados: std::collections::BTreeMap::new(),
        congelado: false,
    };

    fn banco_de(n: usize) -> Vec<Pregunta> {
        (0..n).map(|i| pregunta(&format!("q{i}"), &format!("c{i}"))).collect()
    }

    fn historial_de(respuestas: &[(usize, bool)]) -> Vec<Respuesta> {
        respuestas
            .iter()
            .enumerate()
            .map(|(k, &(i, acierto))| {
                let ts = format!("1970-01-01T{:02}:{:02}:00Z", k / 60, k % 60);
                respuesta(&format!("q{i}"), &ts, acierto)
            })
            .collect()
    }

    const TRAS: i64 = 2 * 3600;

    fn cerca(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} ≠ {b}");
    }

    #[test]
    fn la_probabilidad_de_una_nota_cuenta_los_aciertos_menos_la_penalizacion_de_los_fallos() {
        cerca(probabilidad(1.0, None, 5.0, &PRUEBA), 1.0);
        cerca(probabilidad(0.0, None, 5.0, &PRUEBA), 0.0);
        cerca(probabilidad(0.5, None, 5.0, &PRUEBA), 0.5880985260009766);
        cerca(probabilidad(0.5, Some(0.25), 5.0, &PRUEBA), 0.6828711582842681);
        cerca(probabilidad(0.0, Some(0.25), 5.0, &PRUEBA), 0.000935391579332645);
        cerca(probabilidad(0.5, None, 7.5, &PRUEBA), 0.020694732666015625);
        cerca(probabilidad(0.5, Some(0.25), 7.5, &PRUEBA), 0.07904140886862707);
        cerca(probabilidad(0.9, Some(0.25), 10.0, &PRUEBA), 0.21029776386659405);
    }

    #[test]
    fn lo_que_no_sabes_acierta_con_tu_porcentaje_en_las_vencidas_y_lo_no_visto_a_ciegas() {
        let h = historial_de(&[(0, false), (0, true), (1, false), (1, false), (2, true), (2, true)]);
        cerca(acierto_en_lo_que_no_sabes(&LN, &banco_de(3), &h, 1, 1), (0.5 + 0.25) / 2.0);
    }

    #[test]
    fn la_tarjeta_sigue_la_forma_de_contestar_lo_que_no_sabes_con_la_probabilidad_mas_alta() {
        let respuestas: Vec<_> = (0..10).map(|i| (i, true)).chain((10..20).map(|i| (i, false))).collect();
        let t = tarjeta(&LN, &banco_de(20), &historial_de(&respuestas), 5.0, TRAS);
        assert_eq!(t.pronostico.as_ref().unwrap().hoy, 68);
    }

    #[test]
    fn el_camino_cuenta_las_preguntas_para_un_95_y_las_sesiones_salen_del_ritmo() {
        let h = historial_de(&[(0, true), (1, true), (2, true), (3, true)]);
        let t = tarjeta(&LN, &banco_de(20), &h, 10.0, TRAS);
        assert_eq!((t.sabes, t.pronostico.as_ref().unwrap().meta), (4, 20));
        assert_eq!(t.pronostico.as_ref().unwrap().sesiones, "≈2 sesiones");
    }

    #[test]
    fn una_sola_sesion_va_en_singular() {
        let respuestas: Vec<_> = (0..19).map(|i| (i, true)).collect();
        let t = tarjeta(&LN, &banco_de(20), &historial_de(&respuestas), 10.0, TRAS);
        assert_eq!(t.pronostico.as_ref().unwrap().sesiones, "≈1 sesión");
    }

    #[test]
    fn el_ritmo_cuenta_solo_las_60_ultimas_respuestas() {
        let respuestas: Vec<_> = (0..50).map(|i| (i, true)).chain((0..50).map(|_| (0, true))).collect();
        let t = tarjeta(&LN, &banco_de(100), &historial_de(&respuestas), 10.0, TRAS);
        assert_eq!((t.sabes, t.pronostico.as_ref().unwrap().meta), (50, 100));
        assert_eq!(t.pronostico.as_ref().unwrap().sesiones, "≈25 sesiones");
    }

    #[test]
    fn con_un_95_hoy_no_faltan_preguntas_ni_sesiones() {
        let respuestas: Vec<_> = (0..20).map(|i| (i, true)).collect();
        let t = tarjeta(&LN, &banco_de(20), &historial_de(&respuestas), 5.0, TRAS);
        assert_eq!((t.sabes, t.pronostico.as_ref().unwrap().meta, t.pronostico.as_ref().unwrap().hoy), (20, 20, 100));
        assert_eq!(t.pronostico.as_ref().unwrap().sesiones, "✓");
    }

    #[test]
    fn sin_ritmo_las_sesiones_no_se_pueden_calcular() {
        let t = tarjeta(&LN, &banco_de(20), &historial_de(&[(0, false)]), 10.0, TRAS);
        assert_eq!((t.sabes, t.pronostico.as_ref().unwrap().meta), (0, 20));
        assert_eq!(t.pronostico.as_ref().unwrap().sesiones, "? sesiones");
    }

    #[test]
    fn sabes_es_una_pregunta_vista_y_no_vencida() {
        let mut h = historial_de(&[(0, true), (0, true), (1, true), (1, false)]);
        h.push(respuesta("x", "1970-01-01T01:00:00Z", true));
        let t = tarjeta(&LN, &banco_de(3), &h, 5.0, TRAS);
        assert_eq!((t.sabes, t.no_sabes, t.sin_ver), (1, 1, 1));
        let t = tarjeta(&LN, &banco_de(3), &h, 5.0, 30 * 86_400);
        assert_eq!((t.sabes, t.no_sabes, t.sin_ver), (0, 2, 1));
    }

    #[test]
    fn una_duda_sin_historial_acierta_a_ciegas_con_las_opciones_del_examen() {
        let asn = Materia { examen: Examen { opciones: 3, ..LN.examen }, ..LN };
        cerca(acierto_en_lo_que_no_sabes(&asn, &[], &[], 0, 20), 1.0 / 3.0);
    }

    #[test]
    fn la_tarjeta_sin_historial_no_tiene_ritmo() {
        let t = tarjeta(&LN, &banco_de(20), &[], 5.0, TRAS);
        assert_eq!((t.sabes, t.no_sabes, t.sin_ver, t.pronostico.as_ref().unwrap().hoy), (0, 0, 20, 0));
        assert_eq!(t.pronostico.as_ref().unwrap().sesiones, "? sesiones");
    }

    pub(crate) fn datos(banco: &[Pregunta], historial: &[Respuesta]) -> Datos {
        Datos {
            materia: LN,
            banco: banco.to_vec(),
            conceptos: vec![],
            desarrollo: vec![],
            historial: historial.to_vec(),
            historial_de_desarrollo: vec![],
        }
    }

    #[test]
    fn un_examen_lleva_todos_sus_campos_o_solo_las_opciones() {
        let leer = |t: &str| serde_json::from_str::<Examen>(t).map_err(|e| e.to_string());
        let completo = serde_json::to_string(&LN.examen).unwrap();
        assert_eq!(leer(&completo), Ok(LN.examen));
        assert_eq!(leer(r#"{"opciones":3}"#), Ok(Examen { opciones: 3, prueba: None }));
        assert_eq!(serde_json::to_string(&Examen { opciones: 3, prueba: None }).unwrap(), r#"{"opciones":3}"#);
        assert!(
            leer(r#"{"opciones":3,"minutos":20,"penalizacion":0,"preguntas_test":9}"#)
                .unwrap_err()
                .contains("le falta `preguntas_desarrollo`, `pesos`")
        );
    }

    #[test]
    fn una_materia_sin_examen_no_tiene_pronostico_ni_simulacro() {
        let mut d = datos(&banco_de(20), &historial_de(&[(0, true), (1, false)]));
        d.materia.examen.prueba = None;
        let Inicio::Listo { sesion, simulacro, tarjeta, .. } = inicio(&d.materia, &d.banco, &[], &d.historial, None, 5.0, TRAS)
        else {
            panic!()
        };
        assert_eq!((sesion, simulacro), (12, None));
        assert_eq!(tarjeta, Tarjeta { sabes: 1, no_sabes: 1, sin_ver: 18, pronostico: None });
        assert!(super::simulacro(&d, TRAS, &mut Azar::new(1)).is_none());
        let mut ronda = RondaGuardada {
            ids: vec!["q0".into()],
            resultados: vec![None],
            respuestas: vec![],
            simulacro: true,
            repaso: false,
            limite: Some(0),
            desarrollo: None,
        };
        let restaurada = |r: &RondaGuardada| {
            let g = Guardado { guardada: Timestamp::UNIX_EPOCH, ronda: Some(r.clone()), seleccion: None };
            restaurar(&d, &g, TRAS, &mut Azar::new(1)).is_some()
        };
        assert!(!restaurada(&ronda));
        ronda.simulacro = false;
        assert!(restaurada(&ronda));
    }

    fn cierre(preguntas: u32, resultados: &[Resultado]) -> Cierre {
        Cierre { preguntas, resultados: resultados.to_vec(), desarrollo: vec![] }
    }

    fn con_penalizacion(penalizacion: f64) -> Prueba {
        Prueba { penalizacion, ..PRUEBA }
    }

    #[test]
    fn la_nota_suma_un_acierto_resta_la_penalizacion_de_un_fallo_y_no_cuenta_una_en_blanco() {
        use Resultado::*;
        let n = nota_del_simulacro(&cierre(4, &[Acierto, Acierto, Fallo, Blanco]), &con_penalizacion(0.25));
        assert_eq!((n.aciertos, n.fallos, n.en_blanco, n.test.nota.as_deref()), (2, 1, 1, Some("4,38")));
        assert_eq!(nota_del_simulacro(&cierre(2, &[Acierto, Acierto]), &con_penalizacion(0.25)).test.nota.unwrap(), "10");
        assert_eq!(nota_del_simulacro(&cierre(2, &[Fallo, Blanco]), &con_penalizacion(0.25)).test.nota.unwrap(), "-1,25");
        assert_eq!(nota_del_simulacro(&cierre(3, &[Acierto, Fallo]), &con_penalizacion(0.0)).test.nota.unwrap(), "3,33");
    }

    #[test]
    fn el_cierre_al_pasar_el_limite_cuenta_en_blanco_las_preguntas_sin_contestar() {
        let n = nota_del_simulacro(&cierre(20, &[Resultado::Acierto, Resultado::Fallo]), &con_penalizacion(0.25));
        assert_eq!((n.aciertos, n.fallos, n.en_blanco, n.test.nota.as_deref()), (1, 1, 18, Some("0,38")));
        assert_eq!(nota_del_simulacro(&cierre(20, &[]), &con_penalizacion(0.25)).en_blanco, 20);
    }

    #[test]
    fn la_nota_de_un_simulacro_mixto_escala_el_test_a_su_peso_y_suma_el_desarrollo() {
        use NotaDeFsrs::*;
        let ps = Prueba { penalizacion: 0.5, pesos: Pesos { test: 5.0, desarrollo: 5.0 }, ..PRUEBA };
        let mixto = |desarrollo: Vec<Option<NotaDeFsrs>>| Cierre {
            preguntas: 4,
            resultados: vec![Resultado::Acierto, Resultado::Acierto, Resultado::Acierto, Resultado::Fallo],
            desarrollo,
        };
        let n = nota_del_simulacro(&mixto(vec![Some(Again), Some(Hard), Some(Good), Some(Good)]), &ps);
        let parte = |nota: &str, sobre: &str| Some(Parte { nota: Some(nota.into()), sobre: sobre.into() });
        assert_eq!((Some(n.test), n.desarrollo, n.total), (parte("3,13", "5"), parte("3,13", "5"), parte("6,25", "10")));
        let n = nota_del_simulacro(&mixto(vec![Some(Good), None, Some(Good), Some(Good)]), &ps);
        assert_eq!((n.desarrollo.unwrap().nota, n.total.unwrap().nota), (None, None));
        let n = nota_del_simulacro(&mixto(vec![]), &ps);
        assert_eq!((n.test.sobre.as_str(), n.test.nota.as_deref(), n.desarrollo), ("10", Some("6,25"), None));
    }

    #[test]
    fn el_simulacro_saca_al_azar_las_preguntas_del_examen_con_su_reloj() {
        let banco: Vec<Pregunta> = (0..90).map(|i| pregunta(&format!("q{i}"), &format!("c{}", i / 3))).collect();
        let s = simulacro(&datos(&banco, &[]), 0, &mut Azar::new(1)).unwrap();
        assert_eq!((s.segundos, s.preguntas.len()), (25 * 60, 20));
        let otro = simulacro(&datos(&banco, &[]), 0, &mut Azar::new(2)).unwrap();
        assert_ne!(
            s.preguntas.iter().map(|q| &q.id).collect::<Vec<_>>(),
            otro.preguntas.iter().map(|q| &q.id).collect::<Vec<_>>()
        );
        assert_eq!(simulacro(&datos(&banco[..5], &[]), 0, &mut Azar::new(1)).unwrap().preguntas.len(), 5);
    }

    #[test]
    fn el_simulacro_lleva_una_pregunta_por_concepto_y_rellena_con_hermanas_cuando_faltan_conceptos() {
        let conceptos_de = |s: &Simulacro| {
            let mut c: Vec<&str> = s.preguntas.iter().map(|q| q.concepto.as_str()).collect();
            c.sort();
            c.dedup();
            c.len()
        };
        for semilla in 0..20 {
            let grande: Vec<Pregunta> = (0..90).map(|i| pregunta(&format!("q{i}"), &format!("c{}", i / 3))).collect();
            assert_eq!(conceptos_de(&simulacro(&datos(&grande, &[]), 0, &mut Azar::new(semilla)).unwrap()), 20);
            let corto = &grande[..30];
            let s = simulacro(&datos(corto, &[]), 0, &mut Azar::new(semilla)).unwrap();
            let mut ids: Vec<&str> = s.preguntas.iter().map(|q| q.id.as_str()).collect();
            ids.sort();
            ids.dedup();
            assert_eq!((conceptos_de(&s), ids.len()), (10, 20));
        }
    }

    #[test]
    fn una_pregunta_del_simulacro_da_su_probabilidad_y_no_la_de_sus_hermanas() {
        let banco = [pregunta("a1", "a"), pregunta("a2", "a")];
        let historial = [respuesta("a1", &minuto(0, 0), true)];
        let ahora = minuto(0, 0).parse::<Timestamp>().unwrap().as_second();
        let s = simulacro(&datos(&banco, &historial), ahora, &mut Azar::new(1)).unwrap();
        let probabilidad = |id: &str| s.preguntas.iter().find(|q| q.id == id).unwrap().probabilidad.clone();
        assert_eq!((probabilidad("a1").as_str(), probabilidad("a2").as_str()), ("100 %", "sin ver"));
    }

    pub(crate) fn pregunta(id: &str, concepto: &str) -> Pregunta {
        Pregunta {
            id: id.into(),
            concepto: concepto.into(),
            apartado: "rgpd".into(),
            pregunta: format!("¿{id}?"),
            correcta: opcion("sí"),
            distractores: vec![opcion("no"), opcion("a veces"), opcion("nunca")],
        }
    }

    pub(crate) fn opcion(texto: &str) -> Opcion {
        Opcion { texto: texto.into(), explicacion: format!("por {texto}") }
    }

    fn textos(opciones: &[Opcion]) -> Vec<&str> {
        opciones.iter().map(|o| o.texto.as_str()).collect()
    }

    #[test]
    fn el_texto_para_copiar_lleva_la_pregunta_y_sus_opciones_en_orden_sin_la_solucion() {
        let q = sesion(&LN, &[pregunta("a1", "a")], &[], &[], 0, &mut Azar::new(1)).remove(0);
        assert_eq!(textos(&q.opciones), ["a veces", "sí", "nunca", "no"]);
        assert_eq!(q.copiar, "¿a1?\n\nA) a veces\nB) sí\nC) nunca\nD) no");
    }

    #[test]
    fn cada_opcion_de_la_ronda_lleva_su_explicacion_al_barajarse() {
        let q = sesion(&LN, &[pregunta("a1", "a")], &[], &[], 0, &mut Azar::new(1)).remove(0);
        assert_eq!(q.opciones[1], opcion("sí"));
        assert_eq!(q.opciones[3], opcion("no"));
        assert_eq!(q.correcta, 1);
    }

    #[test]
    fn un_tirador_deja_cada_columna_con_el_15_por_ciento_como_minimo() {
        let c = Columnas::default();
        assert_eq!(mover(c, Tirador::S, 0.3), Columnas { s: 0.3, ..c });
        assert_eq!(mover(c, Tirador::S, 0.0), Columnas { s: 0.08 + 0.15, ..c });
        assert_eq!(mover(c, Tirador::S, 1.0), Columnas { s: 0.92 - 0.15, ..c });
        assert_eq!(mover(c, Tirador::L, -0.2), Columnas { l: 0.0, ..c });
        assert_eq!(mover(c, Tirador::L, 0.9), Columnas { l: 0.5 - 0.15, ..c });
        assert_eq!(mover(c, Tirador::R, 1.4), Columnas { r: 1.0, ..c });
        assert_eq!(mover(c, Tirador::R, 0.1), Columnas { r: 0.5 + 0.15, ..c });
    }

    #[test]
    fn una_pregunta_editada_lleva_cada_opcion_a_su_sitio_del_banco_y_la_ronda_conserva_su_orden() {
        let banco = [pregunta("a1", "a")];
        let q = sesion(&LN, &banco, &[], &[], 0, &mut Azar::new(1)).remove(0);
        assert_eq!(textos(&q.opciones), ["a veces", "sí", "nunca", "no"]);
        let e = Edicion {
            pregunta: "¿a1 bien?".into(),
            opciones: vec![
                opcion("a ratos"),
                opcion("claro"),
                opcion("jamás"),
                Opcion { texto: "no".into(), explicacion: "porque no".into() },
            ],
        };
        let r = editar(&banco, &q, &e).unwrap();
        assert_eq!((r.banco.pregunta.as_str(), &r.banco.correcta), ("¿a1 bien?", &opcion("claro")));
        assert_eq!(textos(&r.banco.distractores), ["no", "a ratos", "jamás"]);
        assert_eq!(r.banco.distractores[0].explicacion, "porque no");
        assert_eq!((r.banco.id.as_str(), r.banco.concepto.as_str()), ("a1", "a"));
        assert_eq!((r.ronda.opciones, r.ronda.correcta), (e.opciones.clone(), 1));
        assert_eq!(r.ronda.copiar, "¿a1 bien?\n\nA) a ratos\nB) claro\nC) jamás\nD) no");
        assert_eq!(r.ronda.probabilidad, q.probabilidad);
        assert!(editar(&[pregunta("b1", "b")], &q, &e).is_none(), "sin la pregunta en el banco no hay edición");
    }

    #[test]
    fn una_pregunta_con_otras_opciones_que_las_de_la_ronda_no_se_edita() {
        let banco = [pregunta("a1", "a")];
        let q = sesion(&LN, &banco, &[], &[], 0, &mut Azar::new(1)).remove(0);
        let e = Edicion { pregunta: "¿a1 bien?".into(), opciones: vec![opcion("a ratos"), opcion("claro"), opcion("no")] };
        assert!(editar(&banco, &q, &e).is_none());
    }

    fn concepto(id: &str, pdf: &str, pagina: u32) -> Concepto {
        Concepto {
            id: id.into(),
            apartado: "rgpd".into(),
            idea: format!("La idea de {id}."),
            fuente: Fuente { pdf: pdf.into(), pagina },
        }
    }

    #[test]
    fn la_pregunta_da_la_pagina_de_su_concepto_con_su_imagen_y_el_pdf_en_la_pagina() {
        let conceptos = [concepto("a", "2A _Teoría.pdf", 7)];
        let q = sesion(&LN, &[pregunta("a1", "a")], &conceptos, &[], 0, &mut Azar::new(1)).remove(0);
        let p = q.pagina.unwrap();
        assert_eq!(p.fuente, "2A _Teoría.pdf · pág. 7");
        assert_eq!(p.numero, 7);
        assert_eq!(p.imagen, "paginas/2A _Teoría-7.webp");
        assert_eq!(p.pdf, "pdfs/2A _Teoría.pdf#page=7");
    }

    #[test]
    fn sin_conceptos_la_pregunta_no_tiene_pagina() {
        let q = sesion(&LN, &[pregunta("a1", "a")], &[], &[], 0, &mut Azar::new(1)).remove(0);
        assert!(q.pagina.is_none());
    }

    #[test]
    fn una_pregunta_de_desarrollo_lee_sus_9_formas_y_nada_mas() {
        let formas = [
            "objeto",
            "proceso",
            "comparacion",
            "causa-efecto",
            "estructura",
            "propiedad",
            "clasificacion",
            "contramedida",
            "criterio",
        ];
        for forma in formas {
            let json = format!(
                r#"{{"id": "ssh-d001", "apartado": "ssh", "forma": "{forma}", "enunciado": "Describe SSH.", "modelo": "SSH cifra.", "puntos": ["a"]}}"#
            );
            let d: PreguntaDeDesarrollo = serde_json::from_str(&json).unwrap();
            assert_eq!(serde_json::to_value(d.forma).unwrap(), forma);
        }
        let caso = r#"{"id": "x", "apartado": "ssh", "forma": "caso", "enunciado": "", "modelo": "", "puntos": []}"#;
        assert!(serde_json::from_str::<PreguntaDeDesarrollo>(caso).is_err());
    }

    pub(crate) fn respuesta(id: &str, ts: &str, acierto: bool) -> Respuesta {
        let resultado = if acierto { Resultado::Acierto } else { Resultado::Fallo };
        Respuesta { id: id.into(), ts: ts.parse().unwrap(), resultado }
    }

    #[test]
    fn el_inicio_da_el_titulo_y_las_preguntas_de_la_sesion() {
        let banco = [pregunta("a1", "a"), pregunta("a2", "a"), pregunta("b1", "b")];
        let materia = Materia { titulo: "LN".into(), ..LN };
        let Inicio::Listo { titulo, sesion, simulacro, .. } = inicio(&materia, &banco, &[], &[], None, 5.0, TRAS) else {
            panic!()
        };
        assert_eq!((titulo.as_str(), sesion, simulacro), ("LN", 2, Some(3)));
        assert_eq!(inicio(&materia, &[], &[], &[], None, 5.0, TRAS), Inicio::BancoVacio { titulo: "LN".into() });
    }

    fn par(pdf: &str, apartado: &str) -> Par {
        Par { pdf: pdf.into(), apartado: apartado.into() }
    }

    fn temario() -> (Materia, Vec<Pregunta>, Vec<Concepto>) {
        let tema = |nombre: &str, apartados: &[&str]| Tema {
            nombre: nombre.into(),
            apartados: apartados.iter().map(|a| a.to_string()).collect(),
        };
        let materia = Materia {
            pdfs: [("1.pdf".into(), tema("Uno", &["rgpd"])), ("2.pdf".into(), tema("Dos", &["ens", "riesgos"]))].into(),
            apartados: [("rgpd", "RGPD"), ("ens", "ENS"), ("riesgos", "Riesgos")].map(|(a, n)| (a.into(), n.into())).into(),
            ..LN
        };
        let q = |id: &str, c: &str, apartado: &str| Pregunta { apartado: apartado.into(), ..pregunta(id, c) };
        let banco = vec![q("a1", "a", "rgpd"), q("b1", "b", "ens"), q("b2", "b", "ens"), q("c1", "c", "riesgos")];
        let c = |id: &str, pdf: &str, apartado: &str| Concepto { apartado: apartado.into(), ..concepto(id, pdf, 1) };
        let conceptos = vec![c("a", "1.pdf", "rgpd"), c("b", "2.pdf", "ens"), c("c", "2.pdf", "riesgos")];
        (materia, banco, conceptos)
    }

    #[test]
    fn sin_seleccion_todo_esta_marcado() {
        let (materia, banco, conceptos) = temario();
        let Inicio::Listo { sesion, temas, parte, .. } = inicio(&materia, &banco, &conceptos, &[], None, 5.0, TRAS) else {
            panic!()
        };
        assert_eq!((sesion, parte), (3, None));
        let resumen: Vec<_> =
            temas.iter().map(|t| (t.nombre.as_str(), t.preguntas, t.apartados.iter().all(|a| a.marcado))).collect();
        assert_eq!(resumen, [("Uno", 1, true), ("Dos", 3, true)]);
        assert_eq!(
            temas[1].apartados.iter().map(|a| (a.nombre.as_str(), a.preguntas)).collect::<Vec<_>>(),
            [("ENS", 2), ("Riesgos", 1)]
        );
    }

    #[test]
    fn cada_tema_y_cada_apartado_cuentan_las_preguntas_que_sabes() {
        let (materia, banco, conceptos) = temario();
        let historial = [respuesta("b1", "2026-01-01T00:00:00Z", true), respuesta("c1", "2026-01-01T00:00:00Z", false)];
        let Inicio::Listo { temas, .. } = inicio(&materia, &banco, &conceptos, &historial, None, 5.0, TRAS) else { panic!() };
        assert_eq!(temas.iter().map(|t| (t.sabes, t.preguntas)).collect::<Vec<_>>(), [(0, 1), (1, 3)]);
        assert_eq!(temas[1].apartados.iter().map(|a| (a.sabes, a.preguntas)).collect::<Vec<_>>(), [(1, 2), (0, 1)]);
    }

    #[test]
    fn la_seleccion_marca_sus_pares_y_las_rondas_salen_de_ella() {
        let (materia, banco, conceptos) = temario();
        let seleccion = [par("2.pdf", "ens"), par("9.pdf", "viejo")];
        let Inicio::Listo { sesion, simulacro, tarjeta, temas, parte, .. } =
            inicio(&materia, &banco, &conceptos, &[], Some(&seleccion), 5.0, TRAS)
        else {
            panic!()
        };
        assert_eq!((sesion, simulacro, tarjeta.sin_ver), (1, Some(2), 2));
        assert_eq!(parte.as_deref(), Some("Solo se muestran 1 de 2 temas"));
        assert_eq!(temas[1].apartados.iter().map(|a| a.marcado).collect::<Vec<_>>(), [true, false]);
        assert!(!temas[0].apartados[0].marcado);
        let ids: Vec<_> = de_la_seleccion(&materia, &banco, &conceptos, Some(&seleccion)).into_iter().map(|q| q.id).collect();
        assert_eq!(ids, ["b1", "b2"]);
    }

    #[test]
    fn la_pregunta_de_la_ronda_lleva_el_nombre_del_apartado() {
        let (materia, banco, conceptos) = temario();
        assert_eq!(sesion(&materia, &banco[..1], &conceptos, &[], 0, &mut Azar::new(1))[0].apartado, "RGPD");
    }

    #[test]
    fn una_seleccion_vacia_da_rondas_de_0_preguntas() {
        let (materia, banco, conceptos) = temario();
        let Inicio::Listo { sesion, simulacro, parte, .. } = inicio(&materia, &banco, &conceptos, &[], Some(&[]), 5.0, TRAS)
        else {
            panic!()
        };
        assert_eq!((sesion, simulacro, parte.as_deref()), (0, Some(0), Some("Solo se muestran 0 de 2 temas")));
    }

    #[test]
    fn con_un_apartado_en_2_temas_la_pagina_del_concepto_dice_el_tema() {
        let (materia, _, _) = temario();
        let mut materia = materia;
        materia.pdfs.get_mut("1.pdf").unwrap().apartados.push("ens".into());
        let banco = [Pregunta { apartado: "ens".into(), ..pregunta("b1", "b") }];
        let conceptos = [Concepto { apartado: "ens".into(), ..concepto("b", "2.pdf", 1) }];
        let Inicio::Listo { temas, .. } = inicio(&materia, &banco, &conceptos, &[], None, 5.0, TRAS) else { panic!() };
        assert_eq!(temas.iter().map(|t| t.preguntas).collect::<Vec<_>>(), [0, 1]);
        assert!(de_la_seleccion(&materia, &banco, &conceptos, Some(&[par("1.pdf", "ens")])).is_empty());
        let Inicio::Listo { temas, .. } = inicio(&materia, &banco, &[], &[], None, 5.0, TRAS) else { panic!() };
        assert_eq!(temas.iter().map(|t| t.preguntas).collect::<Vec<_>>(), [1, 1]);
        assert_eq!(de_la_seleccion(&materia, &banco, &[], Some(&[par("1.pdf", "ens")])).len(), 1);
    }

    fn la_pregunta(banco: &[Pregunta], historial: &[Respuesta], ahora: &str) -> PreguntaDeSesion {
        sesion(&LN, banco, &[], historial, ahora.parse::<Timestamp>().unwrap().as_second(), &mut Azar::new(1)).remove(0)
    }

    #[test]
    fn la_pregunta_muestra_su_probabilidad_de_acierto_que_baja_con_el_tiempo() {
        let banco = [pregunta("a1", "a")];
        let historial = [respuesta("a1", "2026-11-04T12:00:00Z", true)];
        let probabilidad = |ahora| la_pregunta(&banco, &historial, ahora).probabilidad;
        assert_eq!(probabilidad("2026-11-04T12:00:00Z"), "100 %");
        assert_eq!(probabilidad("2026-11-09T06:40:00Z"), "90 %");
        assert_eq!(la_pregunta(&banco, &[], AHORA).probabilidad, "sin ver");
    }

    fn minuto(m: i64, s: i64) -> String {
        format!("2026-11-04T12:{m:02}:{s:02}Z")
    }

    const AHORA: &str = "2026-11-04T13:00:00Z";

    fn conceptos(prefijo: &str, n: usize) -> Vec<Pregunta> {
        (0..n).map(|i| pregunta(&format!("{prefijo}{i}-1"), &format!("{prefijo}{i}"))).collect()
    }

    fn de_la_sesion(banco: &[Pregunta], historial: &[Respuesta]) -> Vec<String> {
        let mut ids: Vec<String> =
            sesion(&LN, banco, &[], historial, AHORA.parse::<Timestamp>().unwrap().as_second(), &mut Azar::new(1))
                .into_iter()
                .map(|q| q.id)
                .collect();
        ids.sort();
        ids
    }

    fn ids(banco: &[Pregunta]) -> Vec<String> {
        let mut ids: Vec<String> = banco.iter().map(|q| q.id.clone()).collect();
        ids.sort();
        ids
    }

    fn fallos(banco: &[Pregunta]) -> Vec<Respuesta> {
        banco.iter().enumerate().map(|(i, q)| respuesta(&q.id, &minuto(i as i64, 0), false)).collect()
    }

    #[test]
    fn la_sesion_saca_primero_los_fallados_hace_mas_tiempo() {
        let banco = conceptos("v", 15);
        assert_eq!(de_la_sesion(&banco, &fallos(&banco)), ids(&banco[..12]));
    }

    #[test]
    fn con_12_fallados_la_sesion_no_lleva_conceptos_sin_ver() {
        let fallados = conceptos("f", 12);
        let sin_ver = conceptos("s", 10);
        assert_eq!(de_la_sesion(&[fallados.clone(), sin_ver].concat(), &fallos(&fallados)), ids(&fallados));
    }

    #[test]
    fn los_fallados_van_antes_que_los_vencidos_y_estos_antes_que_los_sin_ver() {
        let fallados = conceptos("f", 3);
        let vencidos = conceptos("v", 20);
        let sin_ver = conceptos("s", 5);
        let mut historial: Vec<Respuesta> = vencidos
            .iter()
            .enumerate()
            .flat_map(|(i, q)| {
                [
                    respuesta(&q.id, &format!("2026-11-03T11:{i:02}:00Z"), false),
                    respuesta(&q.id, &format!("2026-11-03T11:{i:02}:30Z"), true),
                ]
            })
            .collect();
        historial.extend(fallados.iter().enumerate().map(|(i, q)| respuesta(&q.id, &minuto(40, i as i64), false)));
        let banco = [fallados.clone(), vencidos.clone(), sin_ver].concat();
        assert_eq!(de_la_sesion(&banco, &historial), ids(&[fallados, vencidos[..9].to_vec()].concat()));
    }

    #[test]
    fn los_huecos_que_sobran_se_llenan_con_sin_ver_y_despues_con_los_que_vencen_antes() {
        let vencidos = conceptos("v", 2);
        let sin_ver = conceptos("s", 2);
        let al_dia = conceptos("d", 20);
        let mut historial = fallos(&vencidos);
        historial.extend(al_dia.iter().enumerate().map(|(i, q)| respuesta(&q.id, &minuto(55, i as i64), true)));
        let banco = [vencidos.clone(), sin_ver.clone(), al_dia.clone()].concat();
        assert_eq!(de_la_sesion(&banco, &historial), ids(&[vencidos, sin_ver, al_dia[..8].to_vec()].concat()));
    }

    #[test]
    fn la_sesion_lleva_una_pregunta_por_concepto() {
        let banco = [pregunta("a1", "a"), pregunta("a2", "a"), pregunta("a3", "a"), pregunta("b1", "b")];
        let sesion = sesion(&LN, &banco, &[], &[], 0, &mut Azar::new(1));
        let mut conceptos: Vec<&str> = sesion.iter().map(|q| q.concepto.as_str()).collect();
        conceptos.sort();
        assert_eq!(conceptos, ["a", "b"]);
    }

    #[test]
    fn una_pregunta_fallada_vuelve_aunque_su_hermana_este_al_dia() {
        let banco = [pregunta("a1", "a"), pregunta("a2", "a")];
        let historial = [respuesta("a2", &minuto(0, 0), true), respuesta("a1", &minuto(1, 0), false)];
        let ahora = AHORA.parse::<Timestamp>().unwrap().as_second();
        for semilla in 0..20 {
            let q = sesion(&LN, &banco, &[], &historial, ahora, &mut Azar::new(semilla)).remove(0);
            assert_eq!(q.id, "a1");
        }
    }

    #[test]
    fn una_hermana_sin_ver_entra_antes_que_un_concepto_sin_ver() {
        let banco = [vec![pregunta("a1", "a"), pregunta("a2", "a")], conceptos("b", 12)].concat();
        let historial = [respuesta("a1", &minuto(59, 0), true)];
        let ahora = AHORA.parse::<Timestamp>().unwrap().as_second();
        for semilla in 0..20 {
            let s = sesion(&LN, &banco, &[], &historial, ahora, &mut Azar::new(semilla));
            assert!(s.iter().any(|q| q.id == "a2"), "semilla {semilla}");
            assert_eq!(s.len(), 12);
        }
    }

    #[test]
    fn con_300_conceptos_acertados_en_el_mismo_minuto_salen_los_12_que_vencen_antes() {
        let banco = conceptos("c", 300);
        let historial: Vec<Respuesta> =
            banco.iter().enumerate().map(|(i, q)| respuesta(&q.id, &minuto(0, i as i64 / 5), true)).collect();
        let ahora = minuto(5, 0).parse::<Timestamp>().unwrap().as_second();
        let sesion = sesion(&LN, &banco, &[], &historial, ahora, &mut Azar::new(1));
        let mut indices: Vec<usize> = sesion.iter().map(|q| q.concepto[1..].parse().unwrap()).collect();
        indices.sort();
        assert_eq!(indices.len(), 12);
        assert_eq!(indices[..10], (0..10).collect::<Vec<_>>()[..]);
        assert!(indices[10..].iter().all(|&i| i < 15), "{indices:?}");
    }

    #[test]
    fn la_misma_semilla_da_siempre_el_mismo_orden() {
        let banco = conceptos("c", 30);
        let orden = |semilla| {
            sesion(&LN, &banco, &[], &[], 0, &mut Azar::new(semilla)).into_iter().map(|q| (q.id, q.opciones)).collect::<Vec<_>>()
        };
        assert_eq!(orden(7), orden(7));
        assert_ne!(orden(7), orden(8));
    }

    #[test]
    fn la_pregunta_da_las_opciones_al_azar_y_la_correcta() {
        let banco = [pregunta("a1", "a")];
        let historial = [respuesta("a1", &minuto(0, 0), true)];
        let q = &sesion(&LN, &banco, &[], &historial, 0, &mut Azar::new(3))[0];
        assert_eq!(q.opciones[q.correcta as usize], opcion("sí"));
        let mut opciones = textos(&q.opciones);
        opciones.sort();
        assert_eq!(opciones, ["a veces", "no", "nunca", "sí"]);
    }

    #[test]
    fn corregir_compara_la_opcion_con_la_correcta_y_sin_opcion_es_en_blanco() {
        let q = &sesion(&LN, &[pregunta("a1", "a")], &[], &[], 0, &mut Azar::new(3))[0];
        let otra = (q.correcta + 1) % 4;
        let r = corregir(q, Some(q.correcta), "2026-11-04T12:41:22Z".parse().unwrap()).respuesta;
        assert_eq!(r, Respuesta { id: "a1".into(), ts: "2026-11-04T12:41:22Z".parse().unwrap(), resultado: Resultado::Acierto });
        assert_eq!(corregir(q, Some(otra), Timestamp::UNIX_EPOCH).respuesta.resultado, Resultado::Fallo);
        assert_eq!(corregir(q, None, Timestamp::UNIX_EPOCH).respuesta.resultado, Resultado::Blanco);
    }

    #[test]
    fn corregir_dice_cuando_vuelve_la_pregunta() {
        let q = &sesion(&LN, &[pregunta("a1", "a")], &[], &[], 0, &mut Azar::new(3))[0];
        let otra = (q.correcta + 1) % 4;
        let vuelve = |opcion| corregir(q, opcion, Timestamp::UNIX_EPOCH).vuelve;
        assert_eq!(vuelve(Some(q.correcta)), "vuelve en 5 días");
        assert_eq!(vuelve(Some(otra)), OTRA_SESION);
        assert_eq!(vuelve(None), OTRA_SESION);
    }

    #[test]
    fn el_reloj_cuenta_los_segundos_que_quedan_hasta_0() {
        assert_eq!(restante(1_060_000.0, 1_000_000.0), 60);
        assert_eq!(restante(1_060_000.0, 1_030_400.0), 30);
        assert_eq!(restante(1_060_000.0, 2_000_000.0), 0);
    }

    #[test]
    fn una_pregunta_en_blanco_queda_fallada_y_no_cuenta_en_el_porcentaje_de_las_vencidas() {
        let blanco = |id, ts| Respuesta { resultado: Resultado::Blanco, ..respuesta(id, ts, false) };
        let mut h = historial_de(&[(0, false), (0, true), (1, true)]);
        h.push(blanco("q0", "1970-01-01T00:00:30Z"));
        h.push(blanco("q1", "1970-01-01T00:02:30Z"));
        let t = tarjeta(&LN, &banco_de(2), &h, 5.0, 180);
        assert_eq!((t.sabes, t.no_sabes), (1, 1));
        cerca(acierto_en_lo_que_no_sabes(&LN, &banco_de(2), &h, 1, 0), 1.0);
    }

    fn guardado(guardada: i64, ids: &[&str], resultados: &[Option<Resultado>]) -> Guardado {
        let ids = ids.iter().map(|&i| i.into()).collect();
        Guardado {
            guardada: Timestamp::from_second(guardada).unwrap(),
            ronda: Some(RondaGuardada {
                ids,
                resultados: resultados.to_vec(),
                respuestas: vec![],
                simulacro: false,
                repaso: false,
                limite: None,
                desarrollo: None,
            }),
            seleccion: None,
        }
    }

    #[test]
    fn gana_el_guardado_mas_nuevo() {
        let viejo = guardado(1, &["a1"], &[]);
        let nuevo = Guardado { guardada: Timestamp::from_second(2).unwrap(), ronda: None, seleccion: None };
        assert_eq!(gana(viejo.clone(), nuevo.clone()), nuevo);
        assert_eq!(gana(nuevo.clone(), viejo.clone()), nuevo);
        assert_eq!(gana(viejo.clone(), guardado(1, &["b1"], &[])), viejo);
    }

    #[test]
    fn la_ronda_restaurada_sigue_en_la_primera_pregunta_sin_resultado() {
        let banco = [pregunta("a1", "a"), pregunta("b1", "b"), pregunta("c1", "c")];
        let g = guardado(1, &["c1", "a1", "b1"], &[Some(Resultado::Fallo)]);
        let r = restaurar(&datos(&banco, &[]), &g, 0, &mut Azar::new(1)).unwrap();
        assert_eq!(r.preguntas.iter().map(|q| q.id.as_str()).collect::<Vec<_>>(), ["c1", "a1", "b1"]);
        assert_eq!(r.resultados, [Some(Resultado::Fallo), None, None]);
        assert_eq!((r.simulacro, r.limite), (false, None));
    }

    #[test]
    fn la_ronda_restaurada_guarda_cada_resultado_con_su_pregunta_aunque_haya_saltos() {
        let banco = [pregunta("a1", "a"), pregunta("b1", "b"), pregunta("c1", "c")];
        let g = guardado(1, &["c1", "a1", "b1"], &[None, Some(Resultado::Acierto), None]);
        let r = restaurar(&datos(&banco, &[]), &g, 0, &mut Azar::new(1)).unwrap();
        assert_eq!(r.resultados, [None, Some(Resultado::Acierto), None]);
        assert!(restaurar(&datos(&banco, &[]), &guardado(1, &["a1"], &[None, None]), 0, &mut Azar::new(1)).is_none());
    }

    #[test]
    fn el_simulacro_restaurado_lleva_sus_respuestas_fuera_del_historial() {
        let banco = [pregunta("a1", "a"), pregunta("b1", "b")];
        let mut g = guardado(1, &["a1", "b1"], &[Some(Resultado::Acierto)]);
        let respuestas = vec![respuesta("a1", "1970-01-01T00:00:05Z", true)];
        let ronda = g.ronda.as_mut().unwrap();
        ronda.simulacro = true;
        ronda.respuestas = respuestas.clone();
        let r = restaurar(&datos(&banco, &[]), &g, 0, &mut Azar::new(1)).unwrap();
        assert_eq!(r.respuestas, respuestas);
    }

    #[test]
    fn una_ronda_con_una_pregunta_que_no_esta_en_el_banco_no_se_restaura() {
        let banco = [pregunta("a1", "a")];
        assert!(restaurar(&datos(&banco, &[]), &guardado(1, &["a1", "x9"], &[]), 0, &mut Azar::new(1)).is_none());
        assert!(
            restaurar(
                &datos(&banco, &[]),
                &Guardado { guardada: Timestamp::from_second(1).unwrap(), ronda: None, seleccion: None },
                0,
                &mut Azar::new(1)
            )
            .is_none()
        );
    }

    #[test]
    fn la_union_de_2_historiales_va_en_orden_de_hora_sin_repeticiones() {
        let pc = [respuesta("a1", "2026-01-01T10:00:00Z", true), respuesta("b1", "2026-01-01T12:00:00Z", false)];
        let movil = [respuesta("c1", "2026-01-01T11:00:00Z", true), pc[1].clone()];
        let u = unir(&pc, &movil);
        assert_eq!(u.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["a1", "c1", "b1"]);
        assert_eq!(unir(&movil, &pc), u);
    }
}
