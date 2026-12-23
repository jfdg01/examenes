use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use nucleo::NotaDeFsrs;
use nucleo::desarrollo::{self, LineaDeDesarrollo};
use nucleo::{Concepto, Forma, Fuente, Materia, Opcion, Pregunta, PreguntaDeDesarrollo};
use serde::Deserialize;

fn leer<T: serde::de::DeserializeOwned>(archivo: &Path) -> Result<T, String> {
    let texto = fs::read_to_string(archivo).map_err(|e| format!("{}: {e}", archivo.display()))?;
    serde_json::from_str(&texto).map_err(|e| format!("{}: {e}", archivo.display()))
}

fn leer_si_existe<T: serde::de::DeserializeOwned>(archivo: &Path) -> Result<Option<T>, String> {
    if archivo.exists() { leer(archivo).map(Some) } else { Ok(None) }
}

fn escribir<T: serde::Serialize>(archivo: &Path, datos: &T) -> Result<(), String> {
    let texto = serde_json::to_string_pretty(datos).map_err(|e| e.to_string())? + "\n";
    fs::write(archivo, texto).map_err(|e| format!("{}: {e}", archivo.display()))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo {
    Conceptos,
    Test,
    Desarrollo,
}

impl std::str::FromStr for Tipo {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "conceptos" => Ok(Tipo::Conceptos),
            "test" => Ok(Tipo::Test),
            "desarrollo" => Ok(Tipo::Desarrollo),
            _ => Err(format!("el tipo {s} no es conceptos, test ni desarrollo")),
        }
    }
}

pub fn sigla(concepto: &str) -> bool {
    concepto.starts_with("sigla-")
}

pub type Paginas = HashMap<String, Result<u32, String>>;

pub fn paginas_de(materia: &Materia, carpeta: &Path) -> Paginas {
    let pdfs = materia.pdfs.keys().map(|n| (n, carpeta.join("pdfs").join(n))).filter(|(_, pdf)| pdf.is_file());
    pdfs.map(|(n, pdf)| (n.clone(), paginas(&pdf))).collect()
}

pub fn paginas(pdf: &Path) -> Result<u32, String> {
    let salida = Command::new("pdfinfo").arg(pdf).output().map_err(|e| format!("pdfinfo: {e}"))?;
    String::from_utf8_lossy(&salida.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("Pages:"))
        .and_then(|n| n.trim().parse().ok())
        .ok_or_else(|| format!("pdfinfo no lee {}", pdf.display()))
}

fn comprobar_fuente(id: &str, apartado: &str, fuente: &Fuente, materia: &Materia, paginas: &Paginas, errores: &mut Vec<String>) {
    let nombre = fuente.pdf.as_str();
    let (Some(tema), Some(leidas)) = (materia.pdfs.get(nombre), paginas.get(nombre)) else {
        errores.push(format!("{id}: el pdf no está en materia.json o en pdfs/: {nombre}"));
        return;
    };
    if !tema.apartados.iter().any(|a| a == apartado) {
        errores.push(format!("{id}: el apartado {apartado} no es un apartado de {nombre} en materia.json"));
    }
    match leidas {
        Ok(n) if fuente.pagina == 0 || fuente.pagina > *n => {
            errores.push(format!("{id}: la página {} no está entre las {n} de {nombre}", fuente.pagina))
        }
        Ok(_) => {}
        Err(e) => errores.push(format!("{id}: {e}")),
    }
}

pub fn comprobar(preguntas: &[Pregunta], conceptos: Option<&[Concepto]>, materia: &Materia, paginas: &Paginas) -> Vec<String> {
    let distractores = (materia.examen.opciones as usize).saturating_sub(1);
    let mut errores = Vec::new();
    if conceptos.is_none() && !materia.congelado {
        errores.push("falta conceptos.json, y la materia no está congelada".into());
    }
    let mut vistos = HashSet::new();
    for c in conceptos.unwrap_or_default() {
        if !vistos.insert(&c.id) {
            errores.push(format!("{}: id repetido", c.id));
        }
        comprobar_fuente(&c.id, &c.apartado, &c.fuente, materia, paginas, &mut errores);
    }
    let concepto_de: HashMap<&str, &Concepto> = conceptos.unwrap_or_default().iter().map(|c| (c.id.as_str(), c)).collect();
    let mut vistos = HashSet::new();
    for p in preguntas {
        let id = &p.id;
        if !vistos.insert(id) {
            errores.push(format!("{id}: id repetido"));
        }
        if p.pregunta.trim().is_empty() {
            errores.push(format!("{id}: el enunciado va en blanco"));
        }
        if std::iter::once(&p.correcta).chain(&p.distractores).any(|o| o.texto.trim().is_empty()) {
            errores.push(format!("{id}: una opción va en blanco"));
        }
        let mut textos = std::iter::once(&p.correcta).chain(&p.distractores).flat_map(|o| [&o.texto, &o.explicacion]);
        if textos.any(|t| sin_cerrar(t)) || sin_cerrar(&p.pregunta) {
            errores.push(format!("{id}: un bloque de código no se cierra con ```"));
        }
        if p.distractores.len() != distractores {
            errores.push(format!("{id}: {} distractores, y no {distractores}", p.distractores.len()));
        }
        if p.distractores.iter().any(|d| d.texto == p.correcta.texto) {
            errores.push(format!("{id}: un distractor es la respuesta correcta: {}", p.correcta.texto));
        }
        if p.correcta.explicacion.trim().is_empty() {
            errores.push(format!("{id}: la correcta no tiene explicación"));
        }
        for d in p.distractores.iter().filter(|d| d.explicacion.trim().is_empty()) {
            errores.push(format!("{id}: el distractor {} no tiene explicación", d.texto));
        }
        match (conceptos, concepto_de.get(p.concepto.as_str())) {
            (Some(_), None) => errores.push(format!("{id}: el concepto {} no está en conceptos.json", p.concepto)),
            (Some(_), Some(c)) if c.apartado != p.apartado => {
                errores.push(format!("{id}: el apartado {} no es el de su concepto {}, {}", p.apartado, c.id, c.apartado))
            }
            (None, _) if !materia.pdfs.values().any(|t| t.apartados.contains(&p.apartado)) => {
                errores.push(format!("{id}: el apartado {} no está en ningún tema de materia.json", p.apartado))
            }
            _ => {}
        }
    }
    for (pdf, tema) in &materia.pdfs {
        for a in tema.apartados.iter().filter(|a| !materia.apartados.contains_key(*a)) {
            errores.push(format!("{pdf}: el apartado {a} no tiene nombre en apartados de materia.json"));
        }
    }
    // ADR-0009
    if !materia.congelado {
        errores.extend(cuentas(preguntas, conceptos).mal);
    }
    errores
}

fn sin_cerrar(texto: &str) -> bool {
    texto.matches("```").count() % 2 == 1
}

pub struct Cuentas {
    pub mal: Vec<String>,
    pub sin_preguntas: Vec<String>,
}

pub fn cuentas(preguntas: &[Pregunta], conceptos: Option<&[Concepto]>) -> Cuentas {
    let con_test: HashSet<&str> = preguntas.iter().map(|p| p.apartado.as_str()).collect();
    let mut cuenta: Vec<(&str, usize)> = Vec::new();
    for c in conceptos.unwrap_or_default().iter().filter(|c| con_test.contains(c.apartado.as_str())) {
        if !cuenta.iter().any(|(id, _)| *id == c.id) {
            cuenta.push((&c.id, 0));
        }
    }
    for p in preguntas {
        match cuenta.iter_mut().find(|(c, _)| *c == p.concepto) {
            Some((_, n)) => *n += 1,
            None => cuenta.push((&p.concepto, 1)),
        }
    }
    let mut cuentas = Cuentas { mal: Vec::new(), sin_preguntas: Vec::new() };
    for (concepto, n) in cuenta {
        let esperado = if sigla(concepto) { 1 } else { 3 };
        if n != esperado {
            let s = if n == 1 { "" } else { "s" };
            let lista = if n == 0 { &mut cuentas.sin_preguntas } else { &mut cuentas.mal };
            lista.push(format!("{concepto}: {n} pregunta{s}, y no {esperado}"));
        }
    }
    cuentas
}

pub fn comprobar_desarrollo(desarrollo: &[PreguntaDeDesarrollo], preguntas: &[Pregunta], conceptos: &[Concepto]) -> Vec<String> {
    let del_test: HashSet<&str> = preguntas.iter().map(|p| p.id.as_str()).collect();
    let apartado_de: HashMap<&str, &str> = conceptos.iter().map(|c| (c.id.as_str(), c.apartado.as_str())).collect();
    let mut errores = Vec::new();
    let mut vistos = HashSet::new();
    let mut usos: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for d in desarrollo {
        let id = &d.id;
        if !vistos.insert(id) {
            errores.push(format!("{id}: id repetido"));
        }
        if del_test.contains(id.as_str()) {
            errores.push(format!("{id}: id repetido en preguntas.json"));
        }
        if !(4..=8).contains(&d.puntos.len()) {
            errores.push(format!("{id}: {} puntos, y no de 4 a 8", d.puntos.len()));
        }
        for punto in &d.puntos {
            if apartado_de.get(punto.as_str()) != Some(&d.apartado.as_str()) {
                errores.push(format!("{id}: el punto {punto} no es un concepto de {}", d.apartado));
            }
            if d.forma != Forma::Comparacion {
                usos.entry(punto).or_default().push(id);
            }
        }
    }
    for (concepto, ids) in usos.into_iter().filter(|(_, ids)| ids.len() > 1) {
        errores.push(format!("{concepto}: punto de {}, que no son de la forma comparación", ids.join(" y de ")));
    }
    errores
}

fn cuantas_frases(texto: &str) -> usize {
    let c: Vec<char> = texto.trim().chars().collect();
    let fin = |i: usize| matches!(c[i], '.' | '?' | '!') && c.get(i + 1).is_none_or(|s| s.is_whitespace());
    let cortes = (0..c.len()).filter(|&i| fin(i)).count();
    cortes + usize::from(!c.is_empty() && !fin(c.len() - 1))
}

pub fn frases(desarrollo: &[PreguntaDeDesarrollo]) -> Vec<String> {
    desarrollo
        .iter()
        .map(|d| (d, cuantas_frases(&d.modelo)))
        .filter(|(_, n)| !(4..=8).contains(n))
        .map(|(d, n)| format!("{}: la respuesta modelo tiene {n} frases, y no de 4 a 8", d.id))
        .collect()
}

pub fn huerfanas<'a>(preguntas: &[Pregunta], historial: &'a BTreeSet<String>) -> Vec<&'a str> {
    let ids: HashSet<&str> = preguntas.iter().map(|p| p.id.as_str()).collect();
    historial.iter().map(String::as_str).filter(|id| !ids.contains(id)).collect()
}

pub fn ids_del_historial(historial: &Path) -> Result<BTreeSet<String>, String> {
    #[derive(Deserialize)]
    struct Linea {
        id: String,
    }
    let texto = match fs::read_to_string(historial) {
        Ok(texto) => texto,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(e) => return Err(format!("{}: {e}", historial.display())),
    };
    let mut ids = BTreeSet::new();
    for linea in nucleo::lineas_enteras(texto.as_bytes()) {
        let r: Linea = serde_json::from_slice(linea).map_err(|e| format!("{}: {e}", historial.display()))?;
        ids.insert(r.id);
    }
    Ok(ids)
}

fn absolutos(texto: &str) -> BTreeSet<String> {
    let palabras: Vec<String> =
        texto.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    let solo = |w: &str| matches!(w, "solo" | "sólo" | "sola" | "sóla");
    let absoluto = |w: &str| matches!(w, "siempre" | "nunca") || solo(w) || solo(w.strip_suffix('s').unwrap_or(""));
    palabras
        .iter()
        .enumerate()
        .filter(|(i, w)| absoluto(w) && !(solo(w) && *i > 0 && matches!(palabras[i - 1].as_str(), "un" | "una")))
        .map(|(_, w)| w.clone())
        .collect()
}

pub fn pistas(preguntas: &[Pregunta]) -> Vec<String> {
    let mut avisos = Vec::new();
    for p in preguntas {
        let correcta = absolutos(&p.correcta.texto);
        let sobran: BTreeSet<String> =
            p.distractores.iter().flat_map(|d| absolutos(&d.texto)).filter(|w| !correcta.contains(w)).collect();
        if !sobran.is_empty() {
            let lista = sobran.into_iter().collect::<Vec<_>>().join(", ");
            avisos.push(format!("{}: un distractor dice {lista}, y la correcta no", p.id));
        }
    }
    let largo = |o: &Opcion| o.texto.chars().count();
    let normales: Vec<&Pregunta> = preguntas.iter().filter(|p| !sigla(&p.concepto) && !p.distractores.is_empty()).collect();
    let larga = normales.iter().filter(|p| largo(&p.correcta) > p.distractores.iter().map(largo).max().unwrap_or(0)).count();
    if !normales.is_empty() && larga * 3 > normales.len() {
        avisos.push(format!("la correcta es la opción más larga en {larga} de {} preguntas, más de 1 de cada 3", normales.len()));
    }
    let corta = normales.iter().filter(|p| largo(&p.correcta) < p.distractores.iter().map(largo).min().unwrap_or(0)).count();
    if !normales.is_empty() && corta * 3 > normales.len() {
        avisos.push(format!("la correcta es la opción más corta en {corta} de {} preguntas, más de 1 de cada 3", normales.len()));
    }
    avisos
}

pub fn explicaciones(preguntas: &[Pregunta]) -> Vec<String> {
    let mut avisos = Vec::new();
    let mut matices: HashMap<(&str, &str), &str> = HashMap::new();
    for p in preguntas {
        let n = p.correcta.explicacion.split_whitespace().count();
        if n < 8 {
            avisos.push(format!("{}: la explicación de la correcta tiene {n} palabras, menos de 8", p.id));
        }
        for d in p.distractores.iter().filter(|d| !d.explicacion.trim().is_empty()) {
            let matiz = d.explicacion.trim();
            if let Some(otra) = matices.insert((&p.apartado, matiz), &p.id) {
                avisos.push(format!("{}: la explicación de {} repite el matiz de {otra}: {matiz}", p.id, d.texto));
            }
        }
    }
    avisos
}

pub fn paginas_sin_pregunta(conceptos: &[Concepto], materia: &Materia, paginas: &Paginas) -> Vec<String> {
    let mut citadas: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
    for f in conceptos.iter().map(|c| &c.fuente) {
        citadas.entry(&f.pdf).or_default().insert(f.pagina);
    }
    let mut avisos = Vec::new();
    for (pdf, con) in citadas {
        let Some(&Ok(n)) = paginas.get(pdf) else { continue };
        // ADR-0010
        let razon = |i: &u32| materia.sin_pregunta.get(pdf).is_some_and(|m| m.contains_key(&i.to_string()));
        let lista = |v: Vec<u32>| v.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
        let sin: Vec<u32> = (1..=n).filter(|i| !con.contains(i) && !razon(i)).collect();
        if !sin.is_empty() {
            avisos.push(format!("{pdf}: páginas sin pregunta y sin razón en sin_pregunta: {}", lista(sin)));
        }
        let las_dos: Vec<u32> = con.iter().copied().filter(razon).collect();
        if !las_dos.is_empty() {
            avisos.push(format!("{pdf}: páginas con pregunta y con razón en sin_pregunta: {}", lista(las_dos)));
        }
    }
    avisos
}

#[derive(serde::Serialize, Debug)]
pub struct Informe {
    pub errores: Vec<String>,
    pub avisos: Vec<String>,
}

#[derive(Clone)]
pub struct Banco {
    pub materia: Materia,
    pub preguntas: Vec<Pregunta>,
    pub conceptos: Option<Vec<Concepto>>,
    pub desarrollo: Vec<PreguntaDeDesarrollo>,
}

pub fn examinar(banco: &Banco, paginas: &Paginas, historial: &BTreeSet<String>) -> Informe {
    let Banco { materia, preguntas, conceptos, desarrollo } = banco;
    let conceptos = conceptos.as_deref();
    let errores = [
        comprobar(preguntas, conceptos, materia, paginas),
        comprobar_desarrollo(desarrollo, preguntas, conceptos.unwrap_or_default()),
    ]
    .concat();
    // ADR-0009
    let Cuentas { mal, sin_preguntas } = cuentas(preguntas, conceptos);
    let congelado = if materia.congelado { mal } else { Vec::new() };
    let sin_banco = huerfanas(preguntas, historial);
    let huerfanas = if sin_banco.is_empty() {
        Vec::new()
    } else {
        vec![format!("{} id del historial no están en el banco: {}", sin_banco.len(), sin_banco.join(", "))]
    };
    let avisos = [
        pistas(preguntas),
        explicaciones(preguntas),
        paginas_sin_pregunta(conceptos.unwrap_or_default(), materia, paginas),
        frases(desarrollo),
        congelado,
        sin_preguntas,
        huerfanas,
    ]
    .concat();
    Informe { errores, avisos }
}

pub fn leer_banco(carpeta: &Path) -> Result<Banco, String> {
    Ok(Banco {
        materia: leer(&carpeta.join("materia.json"))?,
        preguntas: leer(&carpeta.join("preguntas.json"))?,
        conceptos: leer_si_existe(&carpeta.join("conceptos.json"))?,
        desarrollo: leer_si_existe(&carpeta.join("desarrollo.json"))?.unwrap_or_default(),
    })
}

pub fn examinar_en(carpeta: &Path, banco: &Banco) -> Result<Informe, String> {
    let historial = ids_del_historial(&carpeta.join("respuestas.jsonl"))?;
    Ok(examinar(banco, &paginas_de(&banco.materia, carpeta), &historial))
}

pub fn informe(carpeta: &Path) -> Result<bool, String> {
    let Informe { errores, avisos } = examinar_en(carpeta, &leer_banco(carpeta)?)?;
    if errores.is_empty() {
        println!("El banco no tiene errores.");
    }
    for e in &errores {
        println!("{e}");
    }
    for aviso in avisos {
        println!("Aviso: {aviso}");
    }
    Ok(errores.is_empty())
}

const PAGINAS_A_LA_VEZ: u32 = 4;

pub fn sacar(carpeta: &Path) -> Result<(), String> {
    let destino = carpeta.join("paginas");
    let textos = carpeta.join("texto");
    for d in [&destino, &textos] {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let leidos = fs::read_dir(carpeta.join("pdfs")).map_err(|e| format!("{}/pdfs: {e}", carpeta.display()))?;
    let mut pdfs: Vec<_> =
        leidos.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "pdf")).collect();
    pdfs.sort();
    for pdf in pdfs {
        let base = pdf.file_stem().unwrap().to_string_lossy();
        let texto = textos.join(format!("{base}.txt"));
        if !texto.exists() {
            let estado =
                Command::new("pdftotext").arg("-layout").arg(&pdf).arg(&texto).status().map_err(|e| format!("pdftotext: {e}"))?;
            if !estado.success() {
                return Err(format!("pdftotext falla en {}", pdf.display()));
            }
        }
        let total = paginas(&pdf)?;
        std::thread::scope(|hilos| {
            let hilos: Vec<_> = (1..=PAGINAS_A_LA_VEZ)
                .map(|desde| {
                    let (pdf, destino, base) = (&pdf, &destino, &base);
                    hilos.spawn(move || {
                        (desde..=total)
                            .step_by(PAGINAS_A_LA_VEZ as usize)
                            .try_for_each(|pagina| sacar_pagina(pdf, pagina, &destino.join(format!("{base}-{pagina}"))))
                    })
                })
                .collect();
            hilos.into_iter().try_for_each(|hilo| hilo.join().unwrap())
        })?;
    }
    Ok(())
}

fn sacar_pagina(pdf: &Path, pagina: u32, nombre: &Path) -> Result<(), String> {
    let webp = nombre.with_added_extension("webp");
    if webp.exists() {
        return Ok(());
    }
    let n = pagina.to_string();
    let estado = Command::new("pdftoppm")
        .args(["-r", "200", "-f", &n, "-l", &n, "-singlefile"])
        .arg(pdf)
        .arg(nombre)
        .status()
        .map_err(|e| format!("pdftoppm: {e}"))?;
    if !estado.success() {
        return Err(format!("pdftoppm falla en la página {pagina} de {}", pdf.display()));
    }
    let ppm = nombre.with_added_extension("ppm");
    let estado = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-y", "-i"])
        .arg(&ppm)
        .args(["-c:v", "libwebp", "-quality", "60"])
        .arg(webp)
        .status()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    fs::remove_file(&ppm).map_err(|e| format!("{}: {e}", ppm.display()))?;
    if !estado.success() {
        return Err(format!("ffmpeg falla en la página {pagina} de {}", pdf.display()));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Fallo {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub gravedad: String,
    #[serde(default)]
    pub fallo: String,
    #[serde(default)]
    pub arreglo: serde_json::Value,
}

pub trait DeUnApartado: serde::Serialize + serde::de::DeserializeOwned {
    const CAMPOS: &[&str];
    fn id(&self) -> &str;
    fn apartado(&self) -> &str;
}

impl DeUnApartado for Pregunta {
    const CAMPOS: &[&str] = &["pregunta", "correcta", "distractores"];
    fn id(&self) -> &str {
        &self.id
    }
    fn apartado(&self) -> &str {
        &self.apartado
    }
}

impl DeUnApartado for PreguntaDeDesarrollo {
    const CAMPOS: &[&str] = &["forma", "enunciado", "modelo", "puntos"];
    fn id(&self) -> &str {
        &self.id
    }
    fn apartado(&self) -> &str {
        &self.apartado
    }
}

impl DeUnApartado for Concepto {
    const CAMPOS: &[&str] = &["idea", "fuente"];
    fn id(&self) -> &str {
        &self.id
    }
    fn apartado(&self) -> &str {
        &self.apartado
    }
}

pub fn aplicar<T: DeUnApartado>(banco: &mut [T], fallos: Vec<Fallo>) -> Vec<Fallo> {
    let mut pendientes = Vec::new();
    for f in fallos {
        let campos = f.arreglo.as_object().filter(|a| !a.is_empty() && a.keys().all(|k| T::CAMPOS.contains(&k.as_str())));
        let item = banco.iter_mut().find(|x| Some(x.id()) == f.id.as_deref());
        let arreglado = campos.zip(item).and_then(|(campos, item)| {
            let mut valor = serde_json::to_value(&*item).ok()?;
            valor.as_object_mut()?.extend(campos.clone());
            *item = serde_json::from_value(valor).ok()?;
            Some(())
        });
        if arreglado.is_none() {
            pendientes.push(f);
        }
    }
    pendientes
}

fn revisar<T: DeUnApartado>(archivo: &Path, informes: &[String]) -> Result<(), String> {
    let mut banco: Vec<T> = leer(archivo)?;
    let mut fallos = Vec::new();
    for informe in informes {
        fallos.extend(leer::<Vec<Fallo>>(Path::new(informe))?);
    }
    let total = fallos.len();
    let pendientes = aplicar(&mut banco, fallos);
    escribir(archivo, &banco)?;
    println!("{} arreglos aplicados.", total - pendientes.len());
    for f in pendientes {
        println!("A mano: {} ({}): {}", f.id.as_deref().unwrap_or("sin id"), f.gravedad, f.fallo);
    }
    Ok(())
}

pub fn revision(carpeta: &Path, tipo: Tipo, informes: &[String]) -> Result<(), String> {
    match tipo {
        Tipo::Conceptos => revisar::<Concepto>(&carpeta.join("conceptos.json"), informes),
        Tipo::Test => revisar::<Pregunta>(&carpeta.join("preguntas.json"), informes),
        Tipo::Desarrollo => revisar::<PreguntaDeDesarrollo>(&carpeta.join("desarrollo.json"), informes),
    }
}

pub fn preparar(carpeta: &Path, tipo: Tipo, apartados: &[String]) -> Result<(), String> {
    let mut materia: Materia = leer(&carpeta.join("materia.json"))?;
    let banco: Vec<Pregunta> = leer(&carpeta.join("preguntas.json"))?;
    let conceptos: Vec<Concepto> = leer_si_existe(&carpeta.join("conceptos.json"))?.unwrap_or_default();
    if let Some(a) = apartados.iter().find(|a| !materia.pdfs.values().any(|t| t.apartados.contains(a))) {
        return Err(format!("el apartado {a} no está en materia.json"));
    }
    let trabajo = carpeta.join("trabajo");
    if let Some(a) = apartados.iter().find(|a| trabajo.join(a).exists()) {
        return Err(format!("{} ya existe", trabajo.join(a).display()));
    }
    let del_lote = |a: &String| apartados.contains(a);
    let conceptos_del_trabajo = match tipo {
        Tipo::Conceptos => {
            let desarrollo: Vec<PreguntaDeDesarrollo> = leer_si_existe(&carpeta.join("desarrollo.json"))?.unwrap_or_default();
            let con_preguntas = banco.iter().map(|p| &p.apartado).chain(desarrollo.iter().map(|d| &d.apartado));
            if let Some(a) = con_preguntas.into_iter().find(|a| del_lote(a)) {
                return Err(format!(
                    "el apartado {a} tiene preguntas de test o de desarrollo: un lote de conceptos las deja sin concepto"
                ));
            }
            let resto: Vec<&Concepto> = conceptos.iter().filter(|c| !del_lote(&c.apartado)).collect();
            materia.sin_pregunta.retain(|pdf, _| !materia.pdfs[pdf].apartados.iter().any(del_lote));
            escribir(&carpeta.join("conceptos.json"), &resto)?;
            escribir(&carpeta.join("materia.json"), &materia)?;
            Vec::new()
        }
        Tipo::Test => {
            let resto = sin_el_lote(carpeta, &banco, &conceptos, apartados, "respuestas.jsonl")?;
            escribir(&carpeta.join("preguntas.json"), &resto)?;
            conceptos
        }
        Tipo::Desarrollo => {
            let desarrollo: Vec<PreguntaDeDesarrollo> = leer_si_existe(&carpeta.join("desarrollo.json"))?.unwrap_or_default();
            let resto = sin_el_lote(carpeta, &desarrollo, &conceptos, apartados, "desarrollo.jsonl")?;
            escribir(&carpeta.join("desarrollo.json"), &resto)?;
            conceptos
        }
    };
    for a in apartados {
        let dir = trabajo.join(a);
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        escribir(&dir.join("materia.json"), &materia)?;
        escribir(&dir.join("preguntas.json"), &Vec::<Pregunta>::new())?;
        escribir(&dir.join("desarrollo.json"), &Vec::<PreguntaDeDesarrollo>::new())?;
        escribir(&dir.join("conceptos.json"), &conceptos_del_trabajo)?;
        std::os::unix::fs::symlink("../../pdfs", dir.join("pdfs")).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    Ok(())
}

fn sin_el_lote<T: DeUnApartado + Clone>(
    carpeta: &Path,
    banco: &[T],
    conceptos: &[Concepto],
    apartados: &[String],
    historial: &str,
) -> Result<Vec<T>, String> {
    if let Some(a) = apartados.iter().find(|a| !conceptos.iter().any(|c| &c.apartado == *a)) {
        return Err(format!("el apartado {a} no tiene conceptos: corre antes un lote de conceptos"));
    }
    let (resto, lote): (Vec<T>, Vec<T>) = banco.iter().cloned().partition(|p| !apartados.iter().any(|a| a == p.apartado()));
    let del_lote: HashSet<&str> = lote.iter().map(|p| p.id()).collect();
    let de_otro: HashSet<&str> = resto.iter().map(|p| p.id()).collect();
    let huerfano = |id: &str| !de_otro.contains(id) && apartados.iter().any(|a| id.starts_with(&format!("{a}-")));
    let usados = ids_del_historial(&carpeta.join(historial))?;
    let de_lote = usados.iter().filter(|id| del_lote.contains(id.as_str()) || huerfano(id)).count();
    if de_lote > 0 {
        return Err(format!(
            "{historial} tiene {de_lote} id de los apartados del lote: el dueño decide antes qué pasa con ellas"
        ));
    }
    if carpeta.join("ronda.json").exists() {
        return Err("ronda.json existe: una ronda a medias usa los id del banco".into());
    }
    Ok(resto)
}

fn unir<T: DeUnApartado>(carpeta: &Path, archivo: &str, apartados: &[String]) -> Result<Vec<T>, String> {
    let mut banco: Vec<T> = leer_si_existe(&carpeta.join(archivo))?.unwrap_or_default();
    for a in apartados {
        let dir = carpeta.join("trabajo").join(a);
        let nuevos: Vec<T> = leer(&dir.join(archivo))?;
        if let Some(x) = nuevos.iter().find(|x| x.apartado() != a || banco.iter().any(|b| b.id() == x.id())) {
            return Err(format!("{}: {} no es del apartado {a}, o ya está en el banco", dir.display(), x.id()));
        }
        banco.extend(nuevos);
    }
    Ok(banco)
}

pub fn montar(carpeta: &Path, tipo: Tipo, apartados: &[String]) -> Result<usize, String> {
    match tipo {
        Tipo::Conceptos => {
            let archivo = carpeta.join("conceptos.json");
            let antes = leer_si_existe::<Vec<Concepto>>(&archivo)?.unwrap_or_default().len();
            let banco: Vec<Concepto> = unir(carpeta, "conceptos.json", apartados)?;
            let mut materia: Materia = leer(&carpeta.join("materia.json"))?;
            for a in apartados {
                let copia: Materia = leer(&carpeta.join("trabajo").join(a).join("materia.json"))?;
                for (pdf, t) in &materia.pdfs {
                    if let (true, Some(razones)) = (t.apartados.contains(a), copia.sin_pregunta.get(pdf)) {
                        materia.sin_pregunta.entry(pdf.clone()).or_default().extend(razones.clone());
                    }
                }
            }
            escribir(&archivo, &banco)?;
            escribir(&carpeta.join("materia.json"), &materia)?;
            Ok(banco.len() - antes)
        }
        Tipo::Test => montar_archivo::<Pregunta>(carpeta, "preguntas.json", apartados),
        Tipo::Desarrollo => montar_archivo::<PreguntaDeDesarrollo>(carpeta, "desarrollo.json", apartados),
    }
}

fn montar_archivo<T: DeUnApartado>(carpeta: &Path, archivo: &str, apartados: &[String]) -> Result<usize, String> {
    let antes = leer_si_existe::<Vec<T>>(&carpeta.join(archivo))?.unwrap_or_default().len();
    let banco: Vec<T> = unir(carpeta, archivo, apartados)?;
    escribir(&carpeta.join(archivo), &banco)?;
    Ok(banco.len() - antes)
}

fn opcion(linea: &str) -> Result<Opcion, String> {
    let mut partes = vec![String::new()];
    let mut letras = linea.chars();
    while let Some(c) = letras.next() {
        match c {
            '\\' => match letras.next() {
                Some(e @ ('|' | '\\')) => partes.last_mut().unwrap().push(e),
                _ => return Err("una «\\» sin «|» ni «\\» detrás".into()),
            },
            '|' => partes.push(String::new()),
            c => partes.last_mut().unwrap().push(c),
        }
    }
    let [texto, explicacion] = &partes[..] else {
        return Err("la opción no tiene un solo «|» sin escapar".into());
    };
    let (texto, explicacion) = (texto.trim(), explicacion.trim());
    if texto.is_empty() || explicacion.is_empty() {
        return Err("la opción tiene un texto o una explicación vacía".into());
    }
    Ok(Opcion { texto: texto.into(), explicacion: explicacion.into() })
}

fn bloque(encabezado: &Linea, lineas: &[Linea]) -> Result<Pregunta, Vec<String>> {
    let mut errores = Vec::new();
    let (mut pregunta, mut correcta, mut distractores) = (Vec::new(), None, Vec::new());
    let (mut lineas_mas, mut lineas_menos) = (0, 0);
    for l in lineas {
        let (es_correcta, resto) = match (l.texto.strip_prefix("+ "), l.texto.strip_prefix("- ")) {
            (Some(c), _) => (true, c),
            (_, Some(d)) => (false, d),
            _ => {
                pregunta.push(l.texto.trim());
                continue;
            }
        };
        if es_correcta {
            lineas_mas += 1;
        } else {
            lineas_menos += 1;
        }
        match opcion(resto) {
            Err(e) => errores.push(l.error(&e)),
            Ok(o) if correcta.iter().chain(&distractores).any(|otra: &Opcion| otra.texto == o.texto) => {
                errores.push(l.error("la opción repite el texto de otra opción"))
            }
            Ok(o) if es_correcta => correcta = Some(o),
            Ok(o) => distractores.push(o),
        }
    }
    if pregunta.len() != 1 || lineas_mas != 1 || lineas_menos == 0 {
        errores.push(encabezado.error("el bloque no tiene una línea de enunciado, una línea + y al menos una línea -"));
    }
    match (correcta, &pregunta[..]) {
        (Some(correcta), [pregunta]) if errores.is_empty() => Ok(Pregunta {
            id: String::new(),
            concepto: encabezado.titulo().into(),
            apartado: String::new(),
            pregunta: pregunta.to_string(),
            correcta,
            distractores,
        }),
        _ => Err(errores),
    }
}

struct Linea {
    numero: usize,
    texto: String,
}

impl Linea {
    fn titulo(&self) -> &str {
        self.texto.strip_prefix("## ").unwrap_or(&self.texto).trim()
    }

    fn error(&self, e: &str) -> String {
        format!("línea {}: {e}: {}", self.numero, self.texto)
    }
}

fn bloques(borrador: &Path) -> Result<Vec<(Linea, Vec<Linea>)>, String> {
    let texto = fs::read_to_string(borrador).map_err(|e| format!("{}: {e}", borrador.display()))?;
    let mut bloques: Vec<(Linea, Vec<Linea>)> = Vec::new();
    for (i, l) in texto.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let linea = Linea { numero: i + 1, texto: l.into() };
        match (l.starts_with("## "), bloques.last_mut()) {
            (true, _) => bloques.push((linea, Vec::new())),
            (false, Some((_, lineas))) => lineas.push(linea),
            (false, None) => return Err(linea.error("una línea antes del primer «## »")),
        }
    }
    if bloques.is_empty() {
        return Err(format!("el borrador no tiene bloques: {}", borrador.display()));
    }
    Ok(bloques)
}

fn bloque_de_concepto(id: &str, apartado: &str, pdf: &str, lineas: &[Linea]) -> Result<Concepto, String> {
    let error = |e: &str| format!("{id}: {e}");
    if !id.starts_with(&format!("{apartado}-")) && !sigla(id) {
        return Err(error(&format!("el id no empieza por {apartado}- ni por sigla-")));
    }
    let (paginas, ideas): (Vec<&String>, Vec<&String>) = lineas.iter().map(|l| &l.texto).partition(|l| l.starts_with('@'));
    let pagina = paginas.iter().map(|l| l[1..].trim().parse::<u32>());
    let ([idea], [Ok(pagina)]) = (&ideas[..], &pagina.collect::<Vec<_>>()[..]) else {
        return Err(error("el bloque no tiene una línea de idea y una línea @ <página>"));
    };
    let fuente = Fuente { pdf: pdf.into(), pagina: *pagina };
    Ok(Concepto { id: id.into(), apartado: apartado.into(), idea: idea.trim().into(), fuente })
}

fn bloque_de_desarrollo(forma: &str, lineas: &[Linea]) -> Result<PreguntaDeDesarrollo, String> {
    let forma: Forma = serde_json::from_value(forma.into()).map_err(|_| format!("la forma {forma} no es una de las 9"))?;
    let (mut enunciado, mut modelo, mut puntos) = (Vec::new(), Vec::new(), Vec::new());
    for l in lineas.iter().map(|l| &l.texto) {
        if let Some(m) = l.strip_prefix("> ") {
            modelo.push(m.trim());
        } else if let Some(p) = l.strip_prefix("- ") {
            puntos.push(p.trim().to_string());
        } else {
            enunciado.push(l.trim());
        }
    }
    let ([enunciado], false, false) = (&enunciado[..], modelo.is_empty(), puntos.is_empty()) else {
        return Err("el bloque no tiene una línea de enunciado, una o más líneas > y una o más líneas -".into());
    };
    let (id, apartado, enunciado, modelo) = (String::new(), String::new(), enunciado.to_string(), modelo.join(" "));
    Ok(PreguntaDeDesarrollo { id, apartado, forma, enunciado, modelo, puntos })
}

pub fn ultimo<'a>(ids: impl IntoIterator<Item = &'a str>, prefijo: &str) -> u32 {
    ids.into_iter().filter_map(|id| id.strip_prefix(prefijo)?.parse().ok()).max().unwrap_or(0)
}

pub fn importar(carpeta: &Path, tipo: Tipo, apartado: &str, borrador: &Path) -> Result<Vec<String>, String> {
    let materia: Materia = leer(&carpeta.join("materia.json"))?;
    let pdfs: Vec<&String> =
        materia.pdfs.iter().filter(|(_, t)| t.apartados.iter().any(|a| a == apartado)).map(|(p, _)| p).collect();
    if pdfs.is_empty() {
        return Err(format!("el apartado {apartado} no está en materia.json"));
    }
    let bloques = bloques(borrador)?;
    match tipo {
        Tipo::Desarrollo => {
            let archivo = carpeta.join("desarrollo.json");
            let mut banco: Vec<PreguntaDeDesarrollo> = leer_si_existe(&archivo)?.unwrap_or_default();
            let prefijo = format!("{apartado}-d");
            let mut n = ultimo(banco.iter().map(|d| d.id.as_str()), &prefijo);
            let mut ids = Vec::new();
            for (i, (encabezado, lineas)) in bloques.iter().enumerate() {
                let forma = encabezado.titulo();
                let mut d = bloque_de_desarrollo(forma, lineas).map_err(|e| format!("el bloque {} ({forma}): {e}", i + 1))?;
                n += 1;
                d.id = format!("{prefijo}{n:03}");
                d.apartado = apartado.into();
                ids.push(d.id.clone());
                banco.push(d);
            }
            escribir(&archivo, &banco)?;
            Ok(ids)
        }
        Tipo::Conceptos => {
            let [pdf] = pdfs[..] else {
                return Err(format!("el apartado {apartado} está en {} PDFs de materia.json", pdfs.len()));
            };
            let archivo = carpeta.join("conceptos.json");
            let mut conceptos: Vec<Concepto> = leer_si_existe(&archivo)?.unwrap_or_default();
            let mut ids = Vec::new();
            for (encabezado, lineas) in &bloques {
                let c = bloque_de_concepto(encabezado.titulo(), apartado, pdf, lineas)?;
                if conceptos.iter().any(|b| b.id == c.id) {
                    return Err(format!("el concepto {} ya está en el banco", c.id));
                }
                ids.push(c.id.clone());
                conceptos.push(c);
            }
            escribir(&archivo, &conceptos)?;
            Ok(ids)
        }
        Tipo::Test => {
            let archivo = carpeta.join("preguntas.json");
            let mut banco: Vec<Pregunta> = leer(&archivo)?;
            let ultimo = |prefijo: String| ultimo(banco.iter().map(|p| p.id.as_str()), &prefijo);
            let (mut normal, mut de_sigla) = (ultimo(format!("{apartado}-")), ultimo(format!("{apartado}-s")));
            let (mut nuevas, mut errores) = (Vec::new(), Vec::new());
            for (encabezado, lineas) in &bloques {
                if banco.iter().any(|b| b.concepto == encabezado.titulo()) {
                    let concepto = encabezado.titulo();
                    errores.push(encabezado.error(&format!("el concepto {concepto} ya está en el banco")));
                }
                let mut p = match bloque(encabezado, lineas) {
                    Ok(p) => p,
                    Err(e) => {
                        errores.extend(e);
                        continue;
                    }
                };
                p.id = if sigla(&p.concepto) {
                    de_sigla += 1;
                    format!("{apartado}-s{de_sigla:02}")
                } else {
                    normal += 1;
                    format!("{apartado}-{normal:03}")
                };
                p.apartado = apartado.into();
                nuevas.push(p);
            }
            if !errores.is_empty() {
                return Err(errores.join("\n"));
            }
            let ids = nuevas.iter().map(|p| p.id.clone()).collect();
            banco.extend(nuevas);
            escribir(&archivo, &banco)?;
            Ok(ids)
        }
    }
}

fn historial_de_desarrollo(carpeta: &Path) -> Result<Vec<LineaDeDesarrollo>, String> {
    let archivo = carpeta.join("desarrollo.jsonl");
    let texto = match fs::read_to_string(&archivo) {
        Ok(texto) => texto,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(format!("{}: {e}", archivo.display())),
    };
    nucleo::lineas_enteras(texto.as_bytes())
        .map(|l| serde_json::from_slice(l).map_err(|e| format!("{}: {e}", archivo.display())))
        .collect()
}

pub fn pendientes(carpeta: &Path) -> Result<String, String> {
    let desarrollo: Vec<PreguntaDeDesarrollo> = leer(&carpeta.join("desarrollo.json"))?;
    let conceptos: Vec<Concepto> = leer(&carpeta.join("conceptos.json"))?;
    let historial = historial_de_desarrollo(carpeta)?;
    let mut texto = String::new();
    for r in desarrollo::sin_corregir(&historial) {
        let q = desarrollo.iter().find(|q| q.id == r.id).ok_or_else(|| format!("{}: no está en desarrollo.json", r.id))?;
        texto += &format!(
            "## {} {}\n\nEnunciado: {}\n\nTexto:\n{}\n\nModelo:\n{}\n\nPuntos:\n",
            r.id, r.ts, q.enunciado, r.texto, q.modelo
        );
        for p in &q.puntos {
            let idea = conceptos.iter().find(|c| c.id == *p).map_or(p.as_str(), |c| c.idea.as_str());
            texto += &format!("- {idea}\n");
        }
        texto += "\n";
    }
    Ok(texto)
}

pub fn corregir(carpeta: &Path, id: &str, ts: &str, nota: &str, ahora: jiff::Timestamp) -> Result<(), String> {
    let nota = match nota {
        "Again" => NotaDeFsrs::Again,
        "Hard" => NotaDeFsrs::Hard,
        "Good" => NotaDeFsrs::Good,
        _ => return Err(format!("la nota {nota} no es Again, Hard ni Good")),
    };
    let ts: jiff::Timestamp = ts.parse().map_err(|e| format!("{ts}: {e}"))?;
    let historial = historial_de_desarrollo(carpeta)?;
    let esta = historial.iter().any(|l| matches!(l, LineaDeDesarrollo::Respuesta(r) if r.id == id && r.ts == ts));
    if !esta {
        return Err(format!("{id} {ts}: no hay esa respuesta en desarrollo.jsonl"));
    }
    let linea = serde_json::to_string(&desarrollo::corregir_respuesta(id, ts, nota, ahora)).map_err(|e| e.to_string())? + "\n";
    let archivo = carpeta.join("desarrollo.jsonl");
    use std::io::Write;
    let texto = fs::read(&archivo).map_err(|e| format!("{}: {e}", archivo.display()))?;
    let largo = nucleo::largo_entero(&texto);
    fs::OpenOptions::new()
        .append(true)
        .open(&archivo)
        .and_then(|mut f| {
            if largo < texto.len() {
                f.set_len(largo as u64)?;
            }
            f.write_all(linea.as_bytes())
        })
        .map_err(|e| format!("{}: {e}", archivo.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nucleo::{Concepto, Forma, Fuente, PreguntaDeDesarrollo, Tema};

    fn pdf(archivo: &Path, n: u32) {
        let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", i + 3)).collect();
        let mut t = format!(
            "%PDF-1.4\n1 0 obj <</Type/Catalog/Pages 2 0 R>> endobj\n2 0 obj <</Type/Pages/Kids[{}]/Count {n}>> endobj\n",
            kids.join(" ")
        );
        for i in 0..n {
            t += &format!("{} 0 obj <</Type/Page/Parent 2 0 R/MediaBox[0 0 100 100]>> endobj\n", i + 3);
        }
        t += "trailer <</Root 1 0 R>>\n%%EOF\n";
        fs::write(archivo, t).unwrap();
    }

    fn carpeta() -> (tempfile::TempDir, Materia) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("pdfs")).unwrap();
        pdf(&dir.path().join("pdfs/1_Legislacion.pdf"), 5);
        let materia = Materia {
            titulo: "LN".into(),
            examen: nucleo::Examen { opciones: 4, prueba: None },
            retencion: 0.9,
            pdfs: BTreeMap::from([
                ("1_Legislacion.pdf".into(), tema("Legislación", &["rgpd", "lssi"])),
                ("2_Teoria.pdf".into(), tema("Teoría", &["ens"])),
            ]),
            apartados: ["rgpd", "lssi", "ens"].map(|a| (a.into(), a.to_uppercase())).into(),
            sin_pregunta: BTreeMap::new(),
            congelado: false,
        };
        (dir, materia)
    }

    fn tema(nombre: &str, apartados: &[&str]) -> Tema {
        Tema { nombre: nombre.into(), apartados: apartados.iter().map(|a| a.to_string()).collect() }
    }

    fn pregunta(id: &str) -> Pregunta {
        Pregunta {
            id: id.into(),
            concepto: "rgpd-brecha-plazo".into(),
            apartado: "rgpd".into(),
            pregunta: "¿En qué plazo notifica el responsable una brecha?".into(),
            correcta: opcion("72 horas"),
            distractores: vec![opcion("24 horas"), opcion("Un mes"), opcion("48 horas")],
        }
    }

    fn opcion(texto: &str) -> Opcion {
        Opcion { texto: texto.into(), explicacion: format!("El plazo del artículo 33 del RGPD no es {texto}.") }
    }

    fn con_pareja(p: Pregunta) -> Vec<Pregunta> {
        vec![p, pregunta("rgpd-002"), pregunta("rgpd-003")]
    }

    fn base() -> Vec<Concepto> {
        vec![concepto("rgpd-brecha-plazo", "rgpd", 5)]
    }

    fn un_error(preguntas: &[Pregunta], texto: &str) {
        let (dir, materia) = carpeta();
        let errores = comprobar(preguntas, Some(&base()), &materia, &paginas_de(&materia, dir.path()));
        assert_eq!(errores.len(), 1, "{errores:?}");
        assert!(errores[0].contains(texto), "{errores:?}");
    }

    #[test]
    fn una_pregunta_valida_no_da_errores() {
        let (dir, materia) = carpeta();
        assert_eq!(
            comprobar(&con_pareja(pregunta("rgpd-001")), Some(&base()), &materia, &paginas_de(&materia, dir.path())),
            Vec::<String>::new()
        );
    }

    #[test]
    fn un_id_repetido_falla() {
        un_error(&[pregunta("rgpd-001"), pregunta("rgpd-001"), pregunta("rgpd-002")], "rgpd-001: id repetido");
    }

    #[test]
    fn un_apartado_sin_nombre_falla() {
        let (dir, mut materia) = carpeta();
        materia.apartados.remove("ens");
        let errores = comprobar(&con_pareja(pregunta("rgpd-001")), Some(&base()), &materia, &paginas_de(&materia, dir.path()));
        assert_eq!(errores, ["2_Teoria.pdf: el apartado ens no tiene nombre en apartados de materia.json"]);
    }

    #[test]
    fn un_numero_de_distractores_distinto_de_opciones_menos_1_falla() {
        for n in [2, 4] {
            let distractores = (0..n).map(|i| opcion(&format!("{i} días"))).collect();
            un_error(&con_pareja(Pregunta { distractores, ..pregunta("rgpd-001") }), &format!("{n} distractores"));
        }
    }

    #[test]
    fn un_distractor_igual_a_la_correcta_falla() {
        let distractores = vec![opcion("24 horas"), opcion("72 horas"), opcion("Un mes")];
        un_error(&con_pareja(Pregunta { distractores, ..pregunta("rgpd-001") }), "correcta: 72 horas");
    }

    #[test]
    fn un_concepto_con_2_o_con_4_preguntas_falla() {
        let (dir, materia) = carpeta();
        let tres = vec![pregunta("rgpd-001"), pregunta("rgpd-002"), pregunta("rgpd-003")];
        assert!(comprobar(&tres, Some(&base()), &materia, &paginas_de(&materia, dir.path())).is_empty());
        un_error(&tres[..2], "rgpd-brecha-plazo: 2 preguntas, y no 3");
        un_error(&[tres, vec![pregunta("rgpd-004")]].concat(), "rgpd-brecha-plazo: 4 preguntas");
    }

    #[test]
    fn sin_conceptos_json_falla_salvo_en_una_materia_congelada() {
        let (dir, materia) = carpeta();
        let tres = con_pareja(pregunta("rgpd-001"));
        assert_eq!(
            comprobar(&tres, None, &materia, &paginas_de(&materia, dir.path())),
            ["falta conceptos.json, y la materia no está congelada"]
        );
        let materia = Materia { congelado: true, ..materia };
        assert!(comprobar(&tres, None, &materia, &paginas_de(&materia, dir.path())).is_empty());
        let fuera = con_pareja(Pregunta { apartado: "nada".into(), ..pregunta("rgpd-001") });
        assert_eq!(
            comprobar(&fuera, None, &materia, &paginas_de(&materia, dir.path())),
            ["rgpd-001: el apartado nada no está en ningún tema de materia.json"]
        );
    }

    #[test]
    fn una_materia_congelada_no_falla_por_la_cuenta_de_un_concepto() {
        let (dir, materia) = carpeta();
        let materia = Materia { congelado: true, ..materia };
        assert!(comprobar(&[pregunta("rgpd-001")], None, &materia, &paginas_de(&materia, dir.path())).is_empty());
        assert_eq!(cuentas(&[pregunta("rgpd-001")], None).mal, ["rgpd-brecha-plazo: 1 pregunta, y no 3"]);
    }

    #[test]
    fn un_concepto_de_sigla_tiene_1_pregunta() {
        let (dir, materia) = carpeta();
        let sigla = |id: &str| Pregunta { concepto: "sigla-rgpd".into(), ..pregunta(id) };
        let conceptos = [concepto("sigla-rgpd", "rgpd", 4)];
        assert!(comprobar(&[sigla("rgpd-001")], Some(&conceptos), &materia, &paginas_de(&materia, dir.path())).is_empty());
        un_error_con(&[sigla("rgpd-001"), sigla("rgpd-002")], &conceptos, "sigla-rgpd: 2 preguntas, y no 1");
    }

    fn concepto(id: &str, apartado: &str, pagina: u32) -> Concepto {
        let fuente = Fuente { pdf: "1_Legislacion.pdf".into(), pagina };
        Concepto { id: id.into(), apartado: apartado.into(), idea: format!("La idea de {id}."), fuente }
    }

    fn con_conceptos() -> (Vec<Pregunta>, Vec<Concepto>) {
        (con_pareja(pregunta("rgpd-001")), vec![concepto("rgpd-brecha-plazo", "rgpd", 5)])
    }

    fn un_error_con(preguntas: &[Pregunta], conceptos: &[Concepto], texto: &str) {
        let (dir, materia) = carpeta();
        let errores = comprobar(preguntas, Some(conceptos), &materia, &paginas_de(&materia, dir.path()));
        assert_eq!(errores.len(), 1, "{errores:?}");
        assert!(errores[0].contains(texto), "{errores:?}");
    }

    #[test]
    fn un_concepto_repetido_fuera_de_su_pdf_o_de_sus_paginas_falla() {
        let (preguntas, c) = con_conceptos();
        let otro = |id: &str, apartado: &str, pagina| [c.clone(), vec![concepto(id, apartado, pagina)]].concat();
        un_error_con(&preguntas, &otro("rgpd-brecha-plazo", "rgpd", 5), "rgpd-brecha-plazo: id repetido");
        un_error_con(&preguntas, &otro("ens-x", "ens", 5), "ens-x: el apartado ens no es un apartado de 1_Legislacion.pdf");
        un_error_con(&preguntas, &otro("lssi-x", "lssi", 6), "lssi-x: la página 6 no está entre las 5");
        let mut fuera = otro("ens-x", "ens", 1);
        fuera[1].fuente.pdf = "2_Teoria.pdf".into();
        un_error_con(&preguntas, &fuera, "ens-x: el pdf no está en materia.json o en pdfs/: 2_Teoria.pdf");
    }

    #[test]
    fn una_pregunta_de_un_concepto_que_no_esta_en_conceptos_json_falla() {
        let (mut preguntas, conceptos) = con_conceptos();
        preguntas.push(Pregunta { concepto: "sigla-rgpd".into(), ..pregunta("rgpd-004") });
        un_error_con(&preguntas, &conceptos, "rgpd-004: el concepto sigla-rgpd no está en conceptos.json");
    }

    #[test]
    fn una_pregunta_de_otro_apartado_que_su_concepto_falla() {
        let (mut preguntas, conceptos) = con_conceptos();
        preguntas[0].apartado = "lssi".into();
        let (dir, materia) = carpeta();
        let errores = comprobar(&preguntas, Some(&conceptos), &materia, &paginas_de(&materia, dir.path()));
        assert!(
            errores.contains(&"rgpd-001: el apartado lssi no es el de su concepto rgpd-brecha-plazo, rgpd".to_string()),
            "{errores:?}"
        );
    }

    #[test]
    fn un_concepto_sin_preguntas_avisa_solo_en_un_apartado_con_preguntas() {
        let (preguntas, c) = con_conceptos();
        let (dir, materia) = carpeta();
        let lssi = [c.clone(), vec![concepto("lssi-cookies", "lssi", 4)]].concat();
        assert!(comprobar(&preguntas, Some(&lssi), &materia, &paginas_de(&materia, dir.path())).is_empty());
        assert!(cuentas(&preguntas, Some(&lssi)).sin_preguntas.is_empty());
        let rgpd = [c.clone(), vec![concepto("rgpd-dpd", "rgpd", 4)]].concat();
        assert!(comprobar(&preguntas, Some(&rgpd), &materia, &paginas_de(&materia, dir.path())).is_empty());
        assert_eq!(cuentas(&preguntas, Some(&rgpd)).sin_preguntas, ["rgpd-dpd: 0 preguntas, y no 3"]);
        let sigla = [c, vec![concepto("sigla-rgpd", "rgpd", 4)]].concat();
        let con_sigla = [preguntas, vec![Pregunta { concepto: "sigla-rgpd".into(), ..pregunta("rgpd-004") }]].concat();
        assert!(comprobar(&con_sigla, Some(&sigla), &materia, &paginas_de(&materia, dir.path())).is_empty());
    }

    #[test]
    fn la_cobertura_de_paginas_mira_las_fuentes_de_los_conceptos() {
        let (dir, materia) = carpeta();
        let (_, mut conceptos) = con_conceptos();
        conceptos.push(concepto("lssi-cookies", "lssi", 4));
        assert_eq!(
            paginas_sin_pregunta(&conceptos, &materia, &paginas_de(&materia, dir.path())),
            ["1_Legislacion.pdf: páginas sin pregunta y sin razón en sin_pregunta: 1, 2, 3"]
        );
    }

    fn conceptos_de_desarrollo() -> Vec<Concepto> {
        (0..9).map(|i| concepto(&format!("rgpd-{i}"), "rgpd", 1)).chain([concepto("lssi-0", "lssi", 1)]).collect()
    }

    fn desarrollo(id: &str, forma: Forma, puntos: std::ops::Range<usize>) -> PreguntaDeDesarrollo {
        PreguntaDeDesarrollo {
            id: id.into(),
            apartado: "rgpd".into(),
            forma,
            enunciado: "Describe el RGPD.".into(),
            modelo: "Uno. Dos. Tres. Cuatro.".into(),
            puntos: puntos.map(|i| format!("rgpd-{i}")).collect(),
        }
    }

    fn errores_de_desarrollo(d: &[PreguntaDeDesarrollo]) -> Vec<String> {
        comprobar_desarrollo(d, &[pregunta("rgpd-001")], &conceptos_de_desarrollo())
    }

    #[test]
    fn una_pregunta_de_desarrollo_valida_no_da_errores() {
        assert!(
            errores_de_desarrollo(&[desarrollo("rgpd-d001", Forma::Objeto, 0..4), desarrollo("rgpd-d002", Forma::Proceso, 4..9)])
                .is_empty()
        );
    }

    #[test]
    fn un_id_de_desarrollo_repetido_o_del_test_falla() {
        let d = |id: &str, r| desarrollo(id, Forma::Objeto, r);
        assert_eq!(errores_de_desarrollo(&[d("rgpd-d001", 0..4), d("rgpd-d001", 4..8)]), ["rgpd-d001: id repetido"]);
        assert_eq!(errores_de_desarrollo(&[d("rgpd-001", 0..4)]), ["rgpd-001: id repetido en preguntas.json"]);
    }

    #[test]
    fn un_punto_que_no_es_un_concepto_de_su_apartado_falla() {
        let mut d = desarrollo("rgpd-d001", Forma::Objeto, 0..4);
        d.puntos[0] = "lssi-0".into();
        d.puntos[1] = "rgpd-no-esta".into();
        assert_eq!(
            errores_de_desarrollo(&[d]),
            [
                "rgpd-d001: el punto lssi-0 no es un concepto de rgpd",
                "rgpd-d001: el punto rgpd-no-esta no es un concepto de rgpd"
            ]
        );
    }

    #[test]
    fn menos_de_4_puntos_o_mas_de_8_falla() {
        assert_eq!(
            errores_de_desarrollo(&[desarrollo("rgpd-d001", Forma::Objeto, 0..3)]),
            ["rgpd-d001: 3 puntos, y no de 4 a 8"]
        );
        assert_eq!(
            errores_de_desarrollo(&[desarrollo("rgpd-d001", Forma::Objeto, 0..9)]),
            ["rgpd-d001: 9 puntos, y no de 4 a 8"]
        );
        assert!(errores_de_desarrollo(&[desarrollo("rgpd-d001", Forma::Objeto, 0..8)]).is_empty());
    }

    #[test]
    fn un_concepto_en_2_preguntas_que_no_son_de_comparacion_falla() {
        let objeto = desarrollo("rgpd-d001", Forma::Objeto, 0..4);
        let comparacion = desarrollo("rgpd-d002", Forma::Comparacion, 2..6);
        assert!(errores_de_desarrollo(&[objeto.clone(), comparacion]).is_empty());
        let proceso = desarrollo("rgpd-d002", Forma::Proceso, 3..7);
        assert_eq!(
            errores_de_desarrollo(&[objeto, proceso]),
            ["rgpd-3: punto de rgpd-d001 y de rgpd-d002, que no son de la forma comparación"]
        );
    }

    #[test]
    fn una_respuesta_modelo_de_menos_de_4_frases_o_de_mas_de_8_es_un_aviso() {
        let con = |modelo: &str| PreguntaDeDesarrollo { modelo: modelo.into(), ..desarrollo("rgpd-d001", Forma::Objeto, 0..4) };
        assert!(frases(&[con("TLS 1.3 cifra. ¿Cómo? Con AES! Y más.")]).is_empty());
        assert_eq!(frases(&[con("Una. Dos. Tres")]), ["rgpd-d001: la respuesta modelo tiene 3 frases, y no de 4 a 8"]);
        assert_eq!(frases(&[con(&"Una. ".repeat(9))]), ["rgpd-d001: la respuesta modelo tiene 9 frases, y no de 4 a 8"]);
    }

    #[test]
    fn una_forma_desconocida_falla_y_la_nombra() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../servidor/tests/datos/prueba");
        let copia = tempfile::tempdir().unwrap();
        fs::create_dir(copia.path().join("pdfs")).unwrap();
        for archivo in ["materia.json", "conceptos.json", "preguntas.json", "desarrollo.json", "pdfs/1_Redes.pdf"] {
            fs::copy(dir.join(archivo), copia.path().join(archivo)).unwrap();
        }
        let texto = fs::read_to_string(copia.path().join("desarrollo.json")).unwrap().replacen("\"proceso\"", "\"caso\"", 1);
        fs::write(copia.path().join("desarrollo.json"), texto).unwrap();
        assert!(informe(copia.path()).unwrap_err().contains("caso"));
    }

    #[test]
    fn la_materia_de_prueba_del_servidor_pasa_la_comprobacion() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../servidor/tests/datos/prueba");
        assert!(informe(&dir).unwrap());
    }

    #[test]
    fn una_opcion_sin_explicacion_falla() {
        let sin = |o: Opcion| Opcion { explicacion: " ".into(), ..o };
        let p = pregunta("rgpd-001");
        un_error(
            &con_pareja(Pregunta { correcta: sin(p.correcta.clone()), ..p.clone() }),
            "rgpd-001: la correcta no tiene explicación",
        );
        let mut distractores = p.distractores.clone();
        distractores[1] = sin(distractores[1].clone());
        un_error(&con_pareja(Pregunta { distractores, ..p }), "rgpd-001: el distractor Un mes no tiene explicación");
    }

    #[test]
    fn una_explicacion_corta_de_la_correcta_o_un_matiz_repetido_en_el_apartado_es_un_aviso() {
        let con = |id: &str, apartado: &str, correcta: &str, matiz: &str| {
            let p = pregunta(id);
            let mut distractores = p.distractores.clone();
            distractores[0].explicacion = matiz.into();
            distractores[1].explicacion = format!("{matiz} en {id}, 1");
            distractores[2].explicacion = format!("{matiz} en {id}, 2");
            let correcta = Opcion { explicacion: correcta.into(), ..p.correcta.clone() };
            Pregunta { apartado: apartado.into(), correcta, distractores, ..p }
        };
        let larga = "El responsable notifica la brecha en 72 horas desde que la conoce.";
        assert!(
            explicaciones(&[con("a", "rgpd", larga, "el plazo es de 72"), con("b", "lssi", larga, "el plazo es de 72")])
                .is_empty()
        );
        assert_eq!(
            explicaciones(&[con("a", "rgpd", "Son 72 horas.", "x")]),
            ["a: la explicación de la correcta tiene 3 palabras, menos de 8"]
        );
        assert_eq!(
            explicaciones(&[con("a", "rgpd", larga, "el plazo es de 72"), con("b", "rgpd", larga, "el plazo es de 72")]),
            ["b: la explicación de 24 horas repite el matiz de a: el plazo es de 72"]
        );
    }

    #[test]
    fn una_pagina_sin_pregunta_ni_razon_o_con_las_dos_es_un_aviso() {
        let (dir, mut materia) = carpeta();
        let razones =
            BTreeMap::from([("1".into(), "portada".into()), ("2".into(), "índice".into()), ("5".into(), "repetida".into())]);
        materia.sin_pregunta = BTreeMap::from([("1_Legislacion.pdf".into(), razones)]);
        assert_eq!(
            paginas_sin_pregunta(
                &[concepto("a", "rgpd", 3), concepto("b", "rgpd", 5)],
                &materia,
                &paginas_de(&materia, dir.path())
            ),
            [
                "1_Legislacion.pdf: páginas sin pregunta y sin razón en sin_pregunta: 4",
                "1_Legislacion.pdf: páginas con pregunta y con razón en sin_pregunta: 5"
            ]
        );
    }

    const BORRADOR: &str = "\
## rgpd-brecha-plazo
¿En qué plazo notifica el responsable una brecha?
+ 72 horas | El RGPD da 72 horas desde que el responsable conoce la brecha.
- 24 horas desde la brecha | Es el plazo de otra norma.
- Un mes | Es el plazo de respuesta al interesado.
- 48 horas \\| \\\\ | No es un plazo del RGPD \\| de nadie.

## sigla-dpd
¿Qué significa DPD?
+ Delegado de Protección de Datos | El DPD supervisa el cumplimiento del RGPD.
- Director de Protección de Datos | x
- Defensor del Público Digital | y
";

    fn para_importar(borrador: &str) -> tempfile::TempDir {
        let (dir, mut materia) = carpeta();
        materia.pdfs.insert("3_Otro.pdf".into(), tema("Otro", &["lssi"]));
        fs::write(dir.path().join("materia.json"), serde_json::to_string(&materia).unwrap()).unwrap();
        let banco = [pregunta("rgpd-007"), Pregunta { concepto: "sigla-aepd".into(), ..pregunta("rgpd-s02") }];
        fs::write(dir.path().join("preguntas.json"), serde_json::to_string(&banco).unwrap()).unwrap();
        fs::write(dir.path().join("borrador.md"), borrador).unwrap();
        dir
    }

    #[test]
    fn importar_anade_cada_bloque_con_el_siguiente_id_libre() {
        let dir = para_importar(&BORRADOR.replace("rgpd-brecha-plazo", "rgpd-brecha-nuevo"));
        let ids = importar(dir.path(), Tipo::Test, "rgpd", &dir.path().join("borrador.md")).unwrap();
        assert_eq!(ids, ["rgpd-008", "rgpd-s03"]);
        let banco: Vec<serde_json::Value> = leer(&dir.path().join("preguntas.json")).unwrap();
        assert_eq!(banco.len(), 4);
        assert_eq!(
            banco[2],
            serde_json::json!({
                "id": "rgpd-008",
                "concepto": "rgpd-brecha-nuevo",
                "apartado": "rgpd",
                "pregunta": "¿En qué plazo notifica el responsable una brecha?",
                "correcta": {
                    "texto": "72 horas",
                    "explicacion": "El RGPD da 72 horas desde que el responsable conoce la brecha."
                },
                "distractores": [
                    { "texto": "24 horas desde la brecha", "explicacion": "Es el plazo de otra norma." },
                    { "texto": "Un mes", "explicacion": "Es el plazo de respuesta al interesado." },
                    { "texto": "48 horas | \\", "explicacion": "No es un plazo del RGPD | de nadie." }
                ]
            })
        );
    }

    #[test]
    fn importar_falla_sin_tocar_el_banco() {
        let nuevo = BORRADOR.replace("rgpd-brecha-plazo", "rgpd-brecha-nuevo");
        let casos = [
            (
                BORRADOR.to_string(),
                "rgpd",
                vec!["línea 1: el concepto rgpd-brecha-plazo ya está en el banco: ## rgpd-brecha-plazo"],
            ),
            (
                nuevo.replace("- Un mes |", "- Un mes"),
                "rgpd",
                vec!["línea 5: la opción no tiene un solo «|» sin escapar: - Un mes Es el plazo de respuesta al interesado."],
            ),
            (
                nuevo.replace("| x", "| x | y"),
                "rgpd",
                vec!["línea 11: la opción no tiene un solo «|» sin escapar: - Director de Protección de Datos | x | y"],
            ),
            (
                nuevo.replace("de otra norma", "de otra \\norma"),
                "rgpd",
                vec!["línea 4: una «\\» sin «|» ni «\\» detrás: - 24 horas desde la brecha | Es el plazo de otra \\norma."],
            ),
            (
                nuevo.replace("| x", "|  "),
                "rgpd",
                vec!["línea 11: la opción tiene un texto o una explicación vacía: - Director de Protección de Datos |  "],
            ),
            (
                nuevo.replace("- Defensor del Público Digital", "- Director de Protección de Datos"),
                "rgpd",
                vec!["línea 12: la opción repite el texto de otra opción: - Director de Protección de Datos | y"],
            ),
            ("\n".into(), "rgpd", vec!["el borrador no tiene bloques"]),
            (
                nuevo.replace("+ Delegado", "- Delegado").replace("- Un mes |", "- Un mes"),
                "rgpd",
                vec![
                    "línea 5: la opción no tiene un solo «|» sin escapar: - Un mes Es el plazo de respuesta al interesado.",
                    "línea 8: el bloque no tiene una línea de enunciado, una línea + y al menos una línea -: ## sigla-dpd",
                ],
            ),
            (
                nuevo.replace("¿Qué significa DPD?", "¿Qué significa DPD?\nOtra línea"),
                "rgpd",
                vec!["línea 8: el bloque no tiene una línea de enunciado, una línea + y al menos una línea -: ## sigla-dpd"],
            ),
            (nuevo.clone(), "nada", vec!["el apartado nada no está en materia.json"]),
        ];
        for (borrador, apartado, errores) in casos {
            let dir = para_importar(&borrador);
            let antes = fs::read_to_string(dir.path().join("preguntas.json")).unwrap();
            let e = importar(dir.path(), Tipo::Test, apartado, &dir.path().join("borrador.md")).unwrap_err();
            let lineas: Vec<&str> = e.lines().collect();
            assert_eq!(lineas.len(), errores.len(), "{e}");
            assert!(lineas.iter().zip(&errores).all(|(l, e)| l.starts_with(e)), "{e}");
            assert_eq!(fs::read_to_string(dir.path().join("preguntas.json")).unwrap(), antes);
        }
    }

    const CONCEPTOS: &str = "\
## rgpd-brecha-nueva
El responsable notifica una brecha a la autoridad en 72 horas desde que la conoce.
@ 4

## sigla-dpd
DPD es el Delegado de Protección de Datos.
@ 2
";

    fn para_importar_conceptos(borrador: &str) -> tempfile::TempDir {
        let dir = para_importar(borrador);
        escribir(&dir.path().join("conceptos.json"), &base()).unwrap();
        dir
    }

    #[test]
    fn importar_anade_cada_concepto_del_borrador_con_la_pagina_de_su_pdf() {
        let dir = para_importar_conceptos(CONCEPTOS);
        let ids = importar(dir.path(), Tipo::Conceptos, "rgpd", &dir.path().join("borrador.md")).unwrap();
        assert_eq!(ids, ["rgpd-brecha-nueva", "sigla-dpd"]);
        let conceptos: Vec<serde_json::Value> = leer(&dir.path().join("conceptos.json")).unwrap();
        assert_eq!(conceptos.len(), 3);
        assert_eq!(
            conceptos[1..],
            [
                serde_json::json!({
                    "id": "rgpd-brecha-nueva",
                    "apartado": "rgpd",
                    "idea": "El responsable notifica una brecha a la autoridad en 72 horas desde que la conoce.",
                    "fuente": { "pdf": "1_Legislacion.pdf", "pagina": 4 }
                }),
                serde_json::json!({
                    "id": "sigla-dpd",
                    "apartado": "rgpd",
                    "idea": "DPD es el Delegado de Protección de Datos.",
                    "fuente": { "pdf": "1_Legislacion.pdf", "pagina": 2 }
                })
            ]
        );
    }

    #[test]
    fn importar_conceptos_falla_sin_tocar_conceptos_json() {
        let casos = [
            (CONCEPTOS.replace("brecha-nueva", "brecha-plazo"), "rgpd", "el concepto rgpd-brecha-plazo ya está en el banco"),
            (CONCEPTOS.replace("sigla-dpd", "rgpd-brecha-nueva"), "rgpd", "el concepto rgpd-brecha-nueva ya está en el banco"),
            (CONCEPTOS.replace("## rgpd-", "## lssi-"), "rgpd", "lssi-brecha-nueva: el id no empieza por rgpd- ni por sigla-"),
            (
                CONCEPTOS.replace("@ 4", "@ cuatro"),
                "rgpd",
                "rgpd-brecha-nueva: el bloque no tiene una línea de idea y una línea @ <página>",
            ),
            (CONCEPTOS.replace("@ 2\n", ""), "rgpd", "sigla-dpd: el bloque no tiene una línea de idea"),
            (CONCEPTOS.replace("@ 2", "Otra idea.\n@ 2"), "rgpd", "sigla-dpd: el bloque no tiene una línea de idea"),
            (CONCEPTOS.replace("## rgpd-", "## lssi-"), "lssi", "el apartado lssi está en 2 PDFs de materia.json"),
            (CONCEPTOS.to_string(), "nada", "el apartado nada no está en materia.json"),
        ];
        for (borrador, apartado, error) in casos {
            let dir = para_importar_conceptos(&borrador);
            let antes = fs::read_to_string(dir.path().join("conceptos.json")).unwrap();
            let e = importar(dir.path(), Tipo::Conceptos, apartado, &dir.path().join("borrador.md")).unwrap_err();
            assert!(e.contains(error), "{e}");
            assert_eq!(fs::read_to_string(dir.path().join("conceptos.json")).unwrap(), antes);
        }
    }

    #[test]
    fn un_texto_en_blanco_es_un_error() {
        let mut p = pregunta("rgpd-001");
        p.pregunta = "  ".into();
        un_error(&con_pareja(p), "el enunciado va en blanco");
        let mut p = pregunta("rgpd-001");
        p.distractores[1].texto = String::new();
        un_error(&con_pareja(p), "una opción va en blanco");
    }

    #[test]
    fn un_bloque_de_codigo_sin_cerrar_es_un_error() {
        let mut p = pregunta("rgpd-001");
        p.pregunta = "¿Qué imprime?\n```rust\nfn main() {}\n```".into();
        let (dir, materia) = carpeta();
        let bien = comprobar(&con_pareja(p.clone()), Some(&base()), &materia, &paginas_de(&materia, dir.path()));
        assert_eq!(bien, Vec::<String>::new());
        p.distractores[0].texto = "```\n1".into();
        un_error(&con_pareja(p), "un bloque de código no se cierra con ```");
    }

    #[test]
    fn examinar_usa_las_paginas_y_el_historial_que_recibe() {
        let (_dir, materia) = carpeta();
        let banco =
            Banco { materia, preguntas: con_pareja(pregunta("rgpd-001")), conceptos: Some(base()), desarrollo: Vec::new() };
        let paginas = Paginas::from([("1_Legislacion.pdf".to_string(), Ok(3))]);
        let informe = examinar(&banco, &paginas, &BTreeSet::from(["viejo-1".to_string()]));
        assert_eq!(informe.errores, ["rgpd-brecha-plazo: la página 5 no está entre las 3 de 1_Legislacion.pdf"]);
        assert!(informe.avisos.contains(&"1 id del historial no están en el banco: viejo-1".to_string()), "{informe:?}");
    }

    #[test]
    fn un_id_del_historial_fuera_del_banco_es_huerfano() {
        let (dir, _) = carpeta();
        let historial = dir.path().join("respuestas.jsonl");
        assert_eq!(huerfanas(&[pregunta("rgpd-001")], &ids_del_historial(&historial).unwrap()), Vec::<&str>::new());
        let lineas: String = ["rgpd-001", "viejo-1", "viejo-1"]
            .map(|id| format!("{{\"id\":\"{id}\",\"ts\":\"2026-11-18T10:00:00Z\",\"resultado\":\"Acierto\"}}\n"))
            .concat();
        fs::write(&historial, lineas).unwrap();
        assert_eq!(huerfanas(&[pregunta("rgpd-001")], &ids_del_historial(&historial).unwrap()), vec!["viejo-1"]);
    }

    #[test]
    fn un_absoluto_solo_en_un_distractor_es_una_pista() {
        let con = |correcta: &str, d: &str| Pregunta {
            correcta: opcion(correcta),
            distractores: vec![opcion(d), opcion("Un mes"), opcion("48 horas")],
            ..pregunta("rgpd-001")
        };
        let avisos = pistas(&[con("72 horas", "Siempre 24 h")]);
        assert_eq!(avisos.len(), 1);
        assert!(avisos[0].contains("siempre"), "{avisos:?}");
        assert!(pistas(&[con("72 horas", "Sólo 24 h")])[0].contains("sólo"));
        assert!(pistas(&[con("72 horas", "Un solo día")]).is_empty());
        assert!(pistas(&[con("Nunca 72 h", "Nunca 24 horas")]).is_empty());
    }

    #[test]
    fn la_correcta_mas_larga_en_mas_de_1_de_cada_3_es_una_pista() {
        let larga = Pregunta { correcta: opcion("72 horas desde que lo sabe"), ..pregunta("rgpd-001") };
        let sigla = Pregunta { concepto: "sigla-rgpd".into(), ..larga.clone() };
        assert!(pistas(&[larga.clone(), pregunta("a"), pregunta("b"), sigla]).is_empty());
        assert_eq!(pistas(&[larga.clone(), larga, pregunta("a")]).len(), 1);
    }

    #[test]
    fn la_correcta_mas_corta_en_mas_de_1_de_cada_3_es_una_pista() {
        let corta = Pregunta { correcta: opcion("72 h"), ..pregunta("rgpd-001") };
        let sigla = Pregunta { concepto: "sigla-rgpd".into(), ..corta.clone() };
        assert!(pistas(&[corta.clone(), pregunta("a"), pregunta("b"), sigla]).is_empty());
        let avisos = pistas(&[corta.clone(), corta, pregunta("a")]);
        assert_eq!(avisos.len(), 1);
        assert!(avisos[0].contains("más corta"), "{avisos:?}");
    }

    #[test]
    fn sacar_da_un_texto_por_pdf_y_una_imagen_por_pagina_y_deja_las_que_ya_existen() {
        let (dir, _) = carpeta();
        pdf(&dir.path().join("pdfs/2 _Teoría.pdf"), 2);
        let paginas = dir.path().join("paginas");
        fs::create_dir(&paginas).unwrap();
        fs::write(paginas.join("1_Legislacion-1.webp"), "ya estaba").unwrap();
        sacar(dir.path()).unwrap();
        let mut nombres: Vec<String> =
            fs::read_dir(&paginas).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        nombres.sort();
        assert_eq!(
            nombres,
            [
                "1_Legislacion-1.webp",
                "1_Legislacion-2.webp",
                "1_Legislacion-3.webp",
                "1_Legislacion-4.webp",
                "1_Legislacion-5.webp",
                "2 _Teoría-1.webp",
                "2 _Teoría-2.webp"
            ]
        );
        assert_eq!(fs::read_to_string(paginas.join("1_Legislacion-1.webp")).unwrap(), "ya estaba");
        const ANCHO_PUNTOS: f64 = 100.0;
        const PPP: f64 = 200.0;
        const ANCHO_PIXELES: u16 = 278;
        const DESDE_ANCHO_WEBP_CON_PERDIDA: usize = 26;
        assert_eq!((ANCHO_PUNTOS * PPP / 72.0).round() as u16, ANCHO_PIXELES);
        let webp = fs::read(paginas.join("1_Legislacion-2.webp")).unwrap();
        let ancho = u16::from_le_bytes(webp[DESDE_ANCHO_WEBP_CON_PERDIDA..DESDE_ANCHO_WEBP_CON_PERDIDA + 2].try_into().unwrap());
        assert_eq!(ancho & 0x3fff, ANCHO_PIXELES);
        assert_eq!(fs::read_to_string(dir.path().join("texto/2 _Teoría.txt")).unwrap().matches('\x0c').count(), 2);
    }

    #[test]
    fn aplicar_cambia_los_campos_del_arreglo_y_da_el_resto() {
        let mut banco = vec![pregunta("rgpd-001")];
        let fallos: Vec<Fallo> = serde_json::from_str(
            r#"[
                {"id": "rgpd-001", "regla": 3, "gravedad": "grave", "fallo": "x", "arreglo": {"correcta": {"texto": "3 días", "explicacion": "x"}}},
                {"id": "rgpd-001", "regla": 5, "gravedad": "leve", "fallo": "y", "arreglo": null},
                {"id": "rgpd-001", "regla": 0, "gravedad": "leve", "fallo": "z", "arreglo": {"id": "rgpd-009"}},
                {"id": "viejo-1", "regla": 3, "gravedad": "grave", "fallo": "w", "arreglo": {"correcta": "1"}},
                {"id": "rgpd-001", "regla": 4, "gravedad": "leve", "fallo": "v", "arreglo": {}},
                {"id": null, "regla": 1, "gravedad": "leve", "fallo": "u", "arreglo": null}
            ]"#,
        )
        .unwrap();
        let pendientes: Vec<String> = aplicar(&mut banco, fallos).into_iter().map(|f| f.fallo).collect();
        assert_eq!(pendientes, ["y", "z", "w", "v", "u"]);
        assert_eq!(banco[0].correcta.texto, "3 días");
        assert_eq!(banco[0].id, "rgpd-001");
    }

    #[test]
    fn aplicar_a_un_concepto_cambia_su_idea_y_su_fuente() {
        let mut banco = vec![concepto("rgpd-brecha-plazo", "rgpd", 5)];
        let fallos: Vec<Fallo> = serde_json::from_str(
            r#"[
                {"id": "rgpd-brecha-plazo", "regla": 0, "gravedad": "leve", "fallo": "x",
                 "arreglo": {"idea": "Otra idea.", "fuente": {"pdf": "1_Legislacion.pdf", "pagina": 7}}},
                {"id": "rgpd-brecha-plazo", "regla": 2, "gravedad": "leve", "fallo": "y", "arreglo": {"correcta": "1"}}
            ]"#,
        )
        .unwrap();
        let pendientes: Vec<String> = aplicar(&mut banco, fallos).into_iter().map(|f| f.fallo).collect();
        assert_eq!(pendientes, ["y"]);
        assert_eq!(banco[0].idea, "Otra idea.");
        assert_eq!(banco[0].fuente.pagina, 7);
    }

    const DESARROLLO: &str = "\
## proceso
Describe cómo notifica el responsable una brecha de datos.
> El responsable notifica la brecha a la autoridad en 72 horas.
> Después avisa a los interesados.
- rgpd-1
- rgpd-2

## comparacion
Compara la LSSI y el RGPD.
> La LSSI regula los servicios.
- rgpd-3
";

    fn para_importar_desarrollo(borrador: &str) -> tempfile::TempDir {
        let dir = para_importar(borrador);
        escribir(&dir.path().join("desarrollo.json"), &vec![desarrollo("rgpd-d002", Forma::Objeto, 0..4)]).unwrap();
        dir
    }

    #[test]
    fn importar_desarrollo_anade_cada_bloque_con_el_siguiente_id_libre() {
        let dir = para_importar_desarrollo(DESARROLLO);
        let ids = importar(dir.path(), Tipo::Desarrollo, "rgpd", &dir.path().join("borrador.md")).unwrap();
        assert_eq!(ids, ["rgpd-d003", "rgpd-d004"]);
        let banco: Vec<serde_json::Value> = leer(&dir.path().join("desarrollo.json")).unwrap();
        assert_eq!(banco.len(), 3);
        assert_eq!(
            banco[1],
            serde_json::json!({
                "id": "rgpd-d003",
                "apartado": "rgpd",
                "forma": "proceso",
                "enunciado": "Describe cómo notifica el responsable una brecha de datos.",
                "modelo": "El responsable notifica la brecha a la autoridad en 72 horas. Después avisa a los interesados.",
                "puntos": ["rgpd-1", "rgpd-2"]
            })
        );
        assert_eq!(banco[2]["forma"], "comparacion");

        let dir = para_importar(DESARROLLO);
        let ids = importar(dir.path(), Tipo::Desarrollo, "nada", &dir.path().join("borrador.md"));
        assert!(ids.unwrap_err().contains("el apartado nada no está en materia.json"));
        let ids = importar(dir.path(), Tipo::Desarrollo, "rgpd", &dir.path().join("borrador.md")).unwrap();
        assert_eq!(ids, ["rgpd-d001", "rgpd-d002"]);
    }

    #[test]
    fn importar_desarrollo_falla_sin_tocar_desarrollo_json() {
        let casos = [
            (DESARROLLO.replace("## proceso", "## caso"), "el bloque 1 (caso): la forma caso no es una de las 9"),
            (DESARROLLO.replace("> La LSSI", "La LSSI"), "el bloque 2 (comparacion): el bloque no tiene"),
            (DESARROLLO.replace("- rgpd-3\n", ""), "el bloque 2 (comparacion): el bloque no tiene"),
            (DESARROLLO.replace("> El responsable", "El responsable"), "el bloque 1 (proceso): el bloque no tiene"),
            ("\n".into(), "el borrador no tiene bloques"),
        ];
        for (borrador, error) in casos {
            let dir = para_importar_desarrollo(&borrador);
            let antes = fs::read_to_string(dir.path().join("desarrollo.json")).unwrap();
            let e = importar(dir.path(), Tipo::Desarrollo, "rgpd", &dir.path().join("borrador.md")).unwrap_err();
            assert!(e.contains(error), "{e}");
            assert_eq!(fs::read_to_string(dir.path().join("desarrollo.json")).unwrap(), antes);
        }
    }

    fn para_un_lote() -> (tempfile::TempDir, Materia) {
        let (dir, mut materia) = carpeta();
        let c = dir.path();
        materia.sin_pregunta.insert("1_Legislacion.pdf".into(), BTreeMap::from([("1".into(), "portada".into())]));
        escribir(&c.join("materia.json"), &materia).unwrap();
        let otra = Pregunta { apartado: "ens".into(), ..pregunta("e1") };
        escribir(&c.join("preguntas.json"), &vec![pregunta("r1"), otra]).unwrap();
        (dir, materia)
    }

    #[test]
    fn preparar_test_vacia_las_preguntas_del_lote_y_montar_las_devuelve() {
        let (dir, materia) = para_un_lote();
        let c = dir.path();
        let apartados = vec!["rgpd".to_string()];
        assert!(preparar(c, Tipo::Test, &apartados).unwrap_err().contains("el apartado rgpd no tiene conceptos"));
        escribir(&c.join("conceptos.json"), &base()).unwrap();
        fs::write(c.join("respuestas.jsonl"), "{\"id\":\"r1\",\"ts\":1,\"resultado\":\"Acierto\"}\n").unwrap();
        assert!(preparar(c, Tipo::Test, &apartados).unwrap_err().contains("respuestas.jsonl"));
        fs::remove_file(c.join("respuestas.jsonl")).unwrap();

        preparar(c, Tipo::Test, &apartados).unwrap();
        let banco: Vec<Pregunta> = leer(&c.join("preguntas.json")).unwrap();
        assert_eq!(banco.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["e1"]);
        assert_eq!(leer::<Materia>(&c.join("materia.json")).unwrap().sin_pregunta, materia.sin_pregunta);
        let t = c.join("trabajo/rgpd");
        assert!(t.join("pdfs/1_Legislacion.pdf").exists());
        assert_eq!(leer::<Vec<Concepto>>(&t.join("conceptos.json")).unwrap(), base());
        assert!(preparar(c, Tipo::Test, &apartados).unwrap_err().contains("ya existe"));

        escribir(&t.join("preguntas.json"), &vec![pregunta("r2")]).unwrap();
        assert_eq!(montar(c, Tipo::Test, &apartados).unwrap(), 1);
        assert_eq!(leer::<Vec<Pregunta>>(&c.join("preguntas.json")).unwrap().len(), 2);
        assert!(montar(c, Tipo::Test, &apartados).unwrap_err().contains("r2"));
    }

    #[test]
    fn preparar_conceptos_falla_con_preguntas_del_lote_y_montar_une_conceptos_y_sin_pregunta() {
        let (dir, materia) = para_un_lote();
        let c = dir.path();
        let otro = concepto("ens-otro", "ens", 1);
        escribir(&c.join("conceptos.json"), &vec![concepto("rgpd-brecha-plazo", "rgpd", 5), otro.clone()]).unwrap();
        let rgpd = vec!["rgpd".to_string()];
        let e = preparar(c, Tipo::Conceptos, &rgpd).unwrap_err();
        assert!(e.contains("el apartado rgpd tiene preguntas de test o de desarrollo"), "{e}");
        let desarrollo = PreguntaDeDesarrollo { apartado: "lssi".into(), ..desarrollo("lssi-d001", Forma::Objeto, 0..4) };
        escribir(&c.join("desarrollo.json"), &vec![desarrollo]).unwrap();
        let lssi = vec!["lssi".to_string()];
        assert!(preparar(c, Tipo::Conceptos, &lssi).unwrap_err().contains("el apartado lssi tiene preguntas"));
        fs::remove_file(c.join("desarrollo.json")).unwrap();
        escribir(&c.join("preguntas.json"), &Vec::<Pregunta>::new()).unwrap();

        preparar(c, Tipo::Conceptos, &rgpd).unwrap();
        assert_eq!(leer::<Vec<Concepto>>(&c.join("conceptos.json")).unwrap(), std::slice::from_ref(&otro));
        assert!(leer::<Materia>(&c.join("materia.json")).unwrap().sin_pregunta.is_empty());
        let t = c.join("trabajo/rgpd");
        assert!(t.join("pdfs/1_Legislacion.pdf").exists());
        assert_eq!(leer::<Vec<Concepto>>(&t.join("conceptos.json")).unwrap(), []);
        assert!(leer::<Vec<Pregunta>>(&t.join("preguntas.json")).unwrap().is_empty());

        escribir(&t.join("conceptos.json"), &vec![concepto("rgpd-nuevo", "rgpd", 2), otro]).unwrap();
        assert!(montar(c, Tipo::Conceptos, &rgpd).unwrap_err().contains("ens-otro"));
        escribir(&t.join("conceptos.json"), &vec![concepto("rgpd-nuevo", "rgpd", 2)]).unwrap();
        escribir(&t.join("materia.json"), &materia).unwrap();
        assert_eq!(montar(c, Tipo::Conceptos, &rgpd).unwrap(), 1);
        assert_eq!(leer::<Vec<Concepto>>(&c.join("conceptos.json")).unwrap().len(), 2);
        assert_eq!(leer::<Materia>(&c.join("materia.json")).unwrap().sin_pregunta, materia.sin_pregunta);
    }

    #[test]
    fn preparar_desarrollo_vacia_las_preguntas_del_lote_y_montar_y_revision_las_devuelven() {
        let (dir, _) = para_un_lote();
        let c = dir.path();
        let apartados = vec!["rgpd".to_string()];
        let otra = PreguntaDeDesarrollo { apartado: "ens".into(), ..desarrollo("ens-d001", Forma::Objeto, 0..4) };
        escribir(&c.join("desarrollo.json"), &vec![desarrollo("rgpd-d001", Forma::Objeto, 0..4), otra.clone()]).unwrap();
        assert!(preparar(c, Tipo::Desarrollo, &apartados).unwrap_err().contains("el apartado rgpd no tiene conceptos"));
        escribir(&c.join("conceptos.json"), &base()).unwrap();
        fs::write(c.join("desarrollo.jsonl"), "{\"id\":\"rgpd-d001\",\"ts\":1,\"texto\":\"x\"}\n").unwrap();
        let e = preparar(c, Tipo::Desarrollo, &apartados).unwrap_err();
        assert!(e.contains("desarrollo.jsonl tiene 1 id de los apartados del lote"), "{e}");
        fs::write(c.join("desarrollo.jsonl"), "{\"id\":\"rgpd-d009\",\"ts\":1,\"texto\":\"x\"}\n").unwrap();
        let e = preparar(c, Tipo::Desarrollo, &apartados).unwrap_err();
        assert!(e.contains("desarrollo.jsonl tiene 1 id de los apartados del lote"), "{e}");
        fs::write(c.join("desarrollo.jsonl"), "{\"id\":\"ens-d001\",\"ts\":1,\"texto\":\"x\"}\n").unwrap();
        fs::write(c.join("ronda.json"), "{}").unwrap();
        assert!(preparar(c, Tipo::Desarrollo, &apartados).unwrap_err().contains("ronda.json"));
        fs::remove_file(c.join("ronda.json")).unwrap();

        preparar(c, Tipo::Desarrollo, &apartados).unwrap();
        assert_eq!(leer::<Vec<PreguntaDeDesarrollo>>(&c.join("desarrollo.json")).unwrap(), std::slice::from_ref(&otra));
        assert_eq!(leer::<Vec<Pregunta>>(&c.join("preguntas.json")).unwrap().len(), 2);
        let t = c.join("trabajo/rgpd");
        assert!(t.join("pdfs/1_Legislacion.pdf").exists());
        assert_eq!(leer::<Vec<Concepto>>(&t.join("conceptos.json")).unwrap(), base());
        assert_eq!(leer::<Vec<PreguntaDeDesarrollo>>(&t.join("desarrollo.json")).unwrap(), []);

        escribir(&t.join("desarrollo.json"), &vec![otra.clone()]).unwrap();
        assert!(montar(c, Tipo::Desarrollo, &apartados).unwrap_err().contains("ens-d001"));
        escribir(&t.join("desarrollo.json"), &vec![desarrollo("rgpd-d001", Forma::Proceso, 0..5)]).unwrap();
        assert_eq!(montar(c, Tipo::Desarrollo, &apartados).unwrap(), 1);
        assert_eq!(leer::<Vec<PreguntaDeDesarrollo>>(&c.join("desarrollo.json")).unwrap().len(), 2);

        let informe = c.join("trabajo/revision-rgpd.json");
        fs::write(&informe, r#"[{"id": "rgpd-d001", "gravedad": "leve", "fallo": "x", "arreglo": {"modelo": "Otra."}}]"#)
            .unwrap();
        revision(c, Tipo::Desarrollo, &[informe.display().to_string()]).unwrap();
        let banco: Vec<PreguntaDeDesarrollo> = leer(&c.join("desarrollo.json")).unwrap();
        assert_eq!(banco.iter().find(|d| d.id == "rgpd-d001").unwrap().modelo, "Otra.");
    }

    #[test]
    fn montar_conceptos_une_el_sin_pregunta_de_dos_apartados_de_un_pdf() {
        let (dir, _) = para_un_lote();
        let c = dir.path();
        escribir(&c.join("preguntas.json"), &Vec::<Pregunta>::new()).unwrap();
        let apartados = vec!["rgpd".to_string(), "lssi".to_string()];
        preparar(c, Tipo::Conceptos, &apartados).unwrap();
        for (a, pagina) in [("rgpd", "2"), ("lssi", "3")] {
            let copia = c.join("trabajo").join(a).join("materia.json");
            let mut materia: Materia = leer(&copia).unwrap();
            materia.sin_pregunta.insert("1_Legislacion.pdf".into(), BTreeMap::from([(pagina.into(), a.into())]));
            escribir(&copia, &materia).unwrap();
        }
        montar(c, Tipo::Conceptos, &apartados).unwrap();
        let razones = BTreeMap::from([("2".into(), "rgpd".into()), ("3".into(), "lssi".into())]);
        assert_eq!(leer::<Materia>(&c.join("materia.json")).unwrap().sin_pregunta["1_Legislacion.pdf"], razones);
    }

    #[test]
    fn pendientes_lista_cada_respuesta_sin_corregir_y_corregir_la_quita() {
        let (dir, _) = carpeta();
        let c = dir.path();
        escribir(&c.join("desarrollo.json"), &[desarrollo("rgpd-d1", Forma::Objeto, 0..2)]).unwrap();
        escribir(&c.join("conceptos.json"), &conceptos_de_desarrollo()).unwrap();
        let ts: jiff::Timestamp = "2026-11-01T10:00:00Z".parse().unwrap();
        let lineas = [
            desarrollo::responder("rgpd-d1", "El RGPD protege datos.", ts),
            desarrollo::responder("rgpd-d1", "", ts + jiff::SignedDuration::from_secs(60)),
        ]
        .concat();
        let texto: String = lineas.iter().map(|l| serde_json::to_string(l).unwrap() + "\n").collect();
        fs::write(c.join("desarrollo.jsonl"), texto + "{\"id\":\"rgpd").unwrap();
        let p = pendientes(c).unwrap();
        assert_eq!(p.matches("## rgpd-d1").count(), 1, "{p}");
        for parte in [
            "2026-11-01T10:00:00Z",
            "Describe el RGPD.",
            "El RGPD protege datos.",
            "Uno. Dos.",
            "- La idea de rgpd-0.",
            "- La idea de rgpd-1.",
        ] {
            assert!(p.contains(parte), "{parte}: {p}");
        }
        let ahora: jiff::Timestamp = "2026-11-02T10:00:00Z".parse().unwrap();
        assert!(corregir(c, "rgpd-d1", "2026-11-01T10:00:00Z", "Muy bien", ahora).unwrap_err().contains("no es Again"));
        assert!(corregir(c, "rgpd-d1", "2026-11-01T11:00:00Z", "Good", ahora).unwrap_err().contains("no hay esa respuesta"));
        corregir(c, "rgpd-d1", "2026-11-01T10:00:00Z", "Hard", ahora).unwrap();
        assert_eq!(pendientes(c).unwrap(), "");
        assert_eq!(historial_de_desarrollo(c).unwrap().len(), 3);
    }

    fn instantanea(raiz: &Path) -> BTreeMap<String, Vec<u8>> {
        fn recorrer(raiz: &Path, dir: &Path, fotos: &mut BTreeMap<String, Vec<u8>>) {
            for e in fs::read_dir(dir).unwrap() {
                let ruta = e.unwrap().path();
                let nombre = ruta.strip_prefix(raiz).unwrap().display().to_string();
                if ruta.is_dir() {
                    fotos.insert(nombre, Vec::new());
                    recorrer(raiz, &ruta, fotos);
                } else {
                    fotos.insert(nombre, fs::read(&ruta).unwrap());
                }
            }
        }
        let mut fotos = BTreeMap::new();
        recorrer(raiz, raiz, &mut fotos);
        fotos
    }

    #[test]
    fn un_paso_de_lote_que_falla_deja_el_banco_sin_cambiar() {
        let (dir, _) = para_un_lote();
        let c = dir.path();
        let rgpd = vec!["rgpd".to_string()];
        let lssi = vec!["lssi".to_string()];
        let desarrollo = PreguntaDeDesarrollo { apartado: "lssi".into(), ..desarrollo("lssi-d001", Forma::Objeto, 0..4) };
        escribir(&c.join("desarrollo.json"), &vec![desarrollo]).unwrap();
        let antes = instantanea(c);
        assert!(preparar(c, Tipo::Conceptos, &rgpd).is_err());
        assert!(preparar(c, Tipo::Conceptos, &lssi).is_err());
        assert!(preparar(c, Tipo::Test, &rgpd).is_err());
        assert!(preparar(c, Tipo::Desarrollo, &lssi).is_err());
        assert_eq!(instantanea(c), antes);

        escribir(&c.join("conceptos.json"), &base()).unwrap();
        fs::write(c.join("ronda.json"), "{}").unwrap();
        let antes = instantanea(c);
        assert!(preparar(c, Tipo::Test, &rgpd).is_err());
        assert_eq!(instantanea(c), antes);
        fs::remove_file(c.join("ronda.json")).unwrap();

        fs::write(c.join("respuestas.jsonl"), "{\"id\":\"r1\",\"ts\":1,\"resultado\":\"Acierto\"}\n").unwrap();
        let antes = instantanea(c);
        assert!(preparar(c, Tipo::Test, &rgpd).is_err());
        assert_eq!(instantanea(c), antes);
        fs::remove_file(c.join("respuestas.jsonl")).unwrap();

        preparar(c, Tipo::Test, &rgpd).unwrap();
        escribir(&c.join("trabajo/rgpd/preguntas.json"), &vec![Pregunta { apartado: "rgpd".into(), ..pregunta("e1") }]).unwrap();
        let antes = instantanea(c);
        assert!(montar(c, Tipo::Test, &rgpd).unwrap_err().contains("e1"));
        assert_eq!(instantanea(c), antes);
        escribir(&c.join("trabajo/rgpd/preguntas.json"), &vec![Pregunta { apartado: "ens".into(), ..pregunta("e9") }]).unwrap();
        let antes = instantanea(c);
        assert!(montar(c, Tipo::Test, &rgpd).unwrap_err().contains("e9"));
        assert_eq!(instantanea(c), antes);
    }

    #[test]
    fn preparar_test_falla_con_un_id_sin_pregunta_del_prefijo_del_lote_en_el_historial() {
        let (dir, _) = para_un_lote();
        let c = dir.path();
        escribir(&c.join("conceptos.json"), &base()).unwrap();
        fs::write(c.join("respuestas.jsonl"), "{\"id\":\"rgpd-009\",\"ts\":1,\"resultado\":\"Acierto\"}\n").unwrap();
        let e = preparar(c, Tipo::Test, &["rgpd".to_string()]).unwrap_err();
        assert!(e.contains("respuestas.jsonl tiene 1 id de los apartados del lote"), "{e}");
    }

    #[test]
    fn un_pdf_que_pdfinfo_no_lee_no_da_aviso_de_paginas() {
        let (dir, materia) = carpeta();
        fs::write(dir.path().join("pdfs/3_Roto.pdf"), "no es un pdf").unwrap();
        let roto = Concepto { fuente: Fuente { pdf: "3_Roto.pdf".into(), pagina: 1 }, ..concepto("a", "rgpd", 1) };
        let avisos = paginas_sin_pregunta(&[roto], &materia, &paginas_de(&materia, dir.path()));
        assert!(avisos.iter().all(|a| !a.starts_with("3_Roto.pdf")), "{avisos:?}");
    }

    #[test]
    fn una_respuesta_corregida_otra_vez_cuenta_con_su_correccion_mas_nueva() {
        let (dir, _) = carpeta();
        let c = dir.path();
        escribir(&c.join("desarrollo.json"), &[desarrollo("rgpd-d1", Forma::Objeto, 0..2)]).unwrap();
        escribir(&c.join("conceptos.json"), &conceptos_de_desarrollo()).unwrap();
        let ts: jiff::Timestamp = "2026-11-01T10:00:00Z".parse().unwrap();
        let texto: String = desarrollo::responder("rgpd-d1", "El RGPD protege datos.", ts)
            .iter()
            .map(|l| serde_json::to_string(l).unwrap() + "\n")
            .collect();
        fs::write(c.join("desarrollo.jsonl"), texto).unwrap();
        let primera: jiff::Timestamp = "2026-11-02T10:00:00Z".parse().unwrap();
        let segunda: jiff::Timestamp = "2026-11-03T10:00:00Z".parse().unwrap();
        corregir(c, "rgpd-d1", "2026-11-01T10:00:00Z", "Hard", primera).unwrap();
        corregir(c, "rgpd-d1", "2026-11-01T10:00:00Z", "Good", segunda).unwrap();
        let historial = historial_de_desarrollo(c).unwrap();
        let notas: Vec<(NotaDeFsrs, jiff::Timestamp)> = historial
            .iter()
            .filter_map(|l| match l {
                LineaDeDesarrollo::Correccion(x) => Some((x.nota, x.corregida)),
                _ => None,
            })
            .collect();
        assert_eq!(notas, [(NotaDeFsrs::Hard, primera), (NotaDeFsrs::Good, segunda)]);
        assert_eq!(pendientes(c).unwrap(), "");
    }
}
