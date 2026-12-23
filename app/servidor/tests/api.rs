use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use tempfile::TempDir;

const BANCO_LN: &str = include_str!("datos/ln-preguntas.json");

struct Raiz {
    _estudiantes: TempDir,
    gara: std::path::PathBuf,
}

impl Raiz {
    fn new() -> Self {
        let estudiantes = TempDir::new().unwrap();
        let gara = estudiantes.path().join("gara");
        fs::create_dir(&gara).unwrap();
        Raiz { _estudiantes: estudiantes, gara }
    }

    fn path(&self) -> &Path {
        &self.gara
    }
}

fn crear_materia(raiz: &Path, carpeta: &str, titulo: &str, banco: Option<&str>) {
    let dir = raiz.join(carpeta);
    fs::create_dir(&dir).unwrap();
    fs::write(
        dir.join("materia.json"),
        json!({
            "titulo": titulo,
            "examen": {
                "preguntas_test": 20,
                "preguntas_desarrollo": 0,
                "opciones": 4,
                "minutos": 25,
                "penalizacion": 0.25,
                "pesos": { "test": 10.0, "desarrollo": 0.0 }
            },
            "retencion": 0.9,
            "pdfs": {},
            "apartados": {}
        })
        .to_string(),
    )
    .unwrap();
    if let Some(banco) = banco {
        fs::write(dir.join("preguntas.json"), banco).unwrap();
    }
}

fn de_la_lista(carpeta: &str, titulo: &str, vencidas: u32) -> Value {
    json!({ "carpeta": carpeta, "titulo": titulo, "vencidas": vencidas, "faltan": null })
}

#[derive(rust_embed::Embed)]
#[folder = "tests/datos/interfaz"]
struct Interfaz;

async fn arrancar(raiz: &Path) -> String {
    let oyente = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", oyente.local_addr().unwrap());
    tokio::spawn(
        axum::serve(
            oyente,
            servidor::app(raiz.parent().unwrap().to_path_buf(), Interfaz::get, servidor::Identidad::Fija("gara".into())),
        )
        .into_future(),
    );
    url
}

async fn inicio(url: &str, carpeta: &str) -> Value {
    reqwest::get(format!("{url}/{carpeta}/api/inicio")).await.unwrap().error_for_status().unwrap().json().await.unwrap()
}

#[tokio::test]
async fn el_inicio_da_las_cifras_el_banco_y_el_historial() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;

    let inicio = inicio(&url, "ln").await;
    assert_eq!((&inicio["materia"]["titulo"], &inicio["materia"]["examen"]["penalizacion"]), (&json!("LN"), &json!(0.25)));
    assert_eq!(inicio["banco"].as_array().unwrap().len(), 6);
    assert_eq!(inicio["historial"], json!([]));
}

#[tokio::test]
async fn el_inicio_va_con_gzip() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;

    let respuesta =
        reqwest::Client::new().get(format!("{url}/ln/api/inicio")).header("accept-encoding", "gzip").send().await.unwrap();
    assert_eq!(respuesta.headers()["content-encoding"], "gzip");
}

#[tokio::test]
async fn una_materia_sin_preguntas_tiene_el_banco_vacio() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "asn", "ASN", None);
    crear_materia(raiz.path(), "ps", "PS", Some("[]"));
    let url = arrancar(raiz.path()).await;

    assert_eq!(inicio(&url, "asn").await["banco"], json!([]));
    assert_eq!(inicio(&url, "ps").await["banco"], json!([]));
}

#[tokio::test]
async fn una_materia_nueva_aparece_al_crear_su_carpeta() {
    let raiz = Raiz::new();
    let url = arrancar(raiz.path()).await;
    let ruta = format!("{url}/nuevo/api/inicio");
    assert_eq!(reqwest::get(&ruta).await.unwrap().status(), 404);

    crear_materia(raiz.path(), "nuevo", "Nuevo", None);

    assert_eq!(inicio(&url, "nuevo").await["materia"]["titulo"], "Nuevo");
}

#[tokio::test]
async fn una_carpeta_sin_materia_json_no_es_una_materia() {
    let raiz = Raiz::new();
    fs::create_dir(raiz.path().join("docs")).unwrap();
    let url = arrancar(raiz.path()).await;

    crear_materia(raiz.path(), "ln", "LN", None);
    for ruta in ["docs/api/inicio", "docs/", "../api/inicio", "docs%2F..%2Fln/api/inicio"] {
        assert_eq!(reqwest::get(format!("{url}/{ruta}")).await.unwrap().status(), 404, "{ruta}");
    }
}

#[tokio::test]
async fn la_ruta_de_la_materia_sirve_la_pagina() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", None);
    let url = arrancar(raiz.path()).await;

    let respuesta = reqwest::get(format!("{url}/ln")).await.unwrap();
    assert_eq!(respuesta.url().path(), "/ln/");
    assert_eq!(respuesta.status(), 200);
    assert!(respuesta.text().await.unwrap().contains("<div id=\"app\">"));
}

async fn responder(url: &str, carpeta: &str, cuerpo: &Value) -> reqwest::StatusCode {
    reqwest::Client::new().post(format!("{url}/{carpeta}/api/respuestas")).json(cuerpo).send().await.unwrap().status()
}

#[tokio::test]
async fn una_respuesta_entra_en_el_historial_una_sola_vez() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;
    let respuesta = json!({ "id": "rgpd-001", "ts": "2026-11-04T12:41:22Z", "resultado": "Blanco" });

    assert_eq!(responder(&url, "ln", &json!([respuesta])).await, 204);
    assert_eq!(responder(&url, "ln", &json!([respuesta])).await, 204);

    let historial = fs::read_to_string(raiz.path().join("ln/respuestas.jsonl")).unwrap();
    assert_eq!(historial, "{\"id\":\"rgpd-001\",\"ts\":\"2026-11-04T12:41:22Z\",\"resultado\":\"Blanco\"}\n");
    assert_eq!(inicio(&url, "ln").await["historial"], json!([respuesta]));
}

#[tokio::test]
async fn una_linea_cortada_del_historial_no_bloquea_la_materia() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let entera = json!({ "id": "rgpd-001", "ts": "2026-11-04T12:41:22Z", "resultado": "Blanco" });
    fs::write(raiz.path().join("ln/respuestas.jsonl"), format!("{entera}\n{{\"id\":\"rgpd-0")).unwrap();
    let url = arrancar(raiz.path()).await;
    let nueva = json!({ "id": "rgpd-002", "ts": "2026-11-04T12:42:00Z", "resultado": "Blanco" });

    assert_eq!(responder(&url, "ln", &json!([nueva])).await, 204);

    assert_eq!(inicio(&url, "ln").await["historial"], json!([entera, nueva]));
}

#[tokio::test]
async fn una_respuesta_mal_formada_no_entra_en_el_historial() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;

    for mala in [
        json!([{ "id": "rgpd-001", "ts": "ayer", "resultado": "Acierto" }]),
        json!([{ "id": "rgpd-001", "ts": "2026-11-04T12:41:22Z", "resultado": "Quizá" }]),
        json!([{ "id": "rgpd-001", "ts": "2026-11-04T12:41:22Z", "acierto": true }]),
        json!([{ "id": "rgpd-001", "ts": "2026-11-04T12:41:22Z", "resultado": "Acierto", "extra": 1 }]),
        json!({ "id": "rgpd-001" }),
    ] {
        assert!(responder(&url, "ln", &mala).await.is_client_error(), "{mala}");
    }
    assert!(!raiz.path().join("ln/respuestas.jsonl").exists());
}

#[tokio::test]
async fn un_campo_de_mas_en_la_materia_o_en_el_banco_da_un_error_que_lo_nombra() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;
    let error = || async { reqwest::get(format!("{url}/ln/api/inicio")).await.unwrap().text().await.unwrap() };

    let materia = raiz.path().join("ln/materia.json");
    let mut e: Value = serde_json::from_str(&fs::read_to_string(&materia).unwrap()).unwrap();
    e["puerto"] = json!(8601);
    fs::write(&materia, e.to_string()).unwrap();
    assert!(error().await.contains("unknown field `puerto`"));

    crear_materia(raiz.path(), "ps", "PS", None);
    let mut banco: Value = serde_json::from_str(BANCO_LN).unwrap();
    banco[0]["dificultad"] = json!(3);
    fs::write(raiz.path().join("ps/preguntas.json"), banco.to_string()).unwrap();
    let texto = reqwest::get(format!("{url}/ps/api/inicio")).await.unwrap().text().await.unwrap();
    assert!(texto.contains("unknown field `dificultad`"), "{texto}");
}

#[tokio::test]
async fn un_campo_que_falta_en_el_examen_o_en_la_materia_da_un_error_que_lo_nombra() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;
    let materia = raiz.path().join("ln/materia.json");
    let original: Value = serde_json::from_str(&fs::read_to_string(&materia).unwrap()).unwrap();

    for (quitar, error) in [
        (&["examen", "pesos"][..], "le falta `pesos`"),
        (&["examen", "opciones"][..], "missing field `opciones`"),
        (&["retencion"][..], "missing field `retencion`"),
    ] {
        let mut m = original.clone();
        let (ultimo, padres) = quitar.split_last().unwrap();
        padres.iter().fold(&mut m, |v, p| &mut v[*p]).as_object_mut().unwrap().remove(*ultimo);
        fs::write(&materia, m.to_string()).unwrap();
        let texto = reqwest::get(format!("{url}/ln/api/inicio")).await.unwrap().text().await.unwrap();
        assert!(texto.contains(error), "{texto}");
    }
}

async fn ronda(url: &str) -> Value {
    reqwest::get(format!("{url}/ln/api/ronda")).await.unwrap().error_for_status().unwrap().json().await.unwrap()
}

async fn guardar_ronda(url: &str, cuerpo: &Value) -> reqwest::StatusCode {
    reqwest::Client::new().put(format!("{url}/ln/api/ronda")).json(cuerpo).send().await.unwrap().status()
}

#[tokio::test]
async fn la_ronda_guardada_vuelve_igual() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;
    assert_eq!(ronda(&url).await, json!({ "guardada": "1970-01-01T00:00:00Z", "ronda": null }));

    let g = json!({ "guardada": "2026-11-21T10:51:16.012Z", "ronda": {
        "ids": ["rgpd-001", "rgpd-002"], "resultados": ["Blanco"], "respuestas": [{ "id": "rgpd-001", "ts": "2026-11-21T10:50:00Z", "resultado": "Blanco" }], "simulacro": true, "limite": 1_795_185_376_012_u64 },
        "seleccion": [{ "pdf": "1_Legislacion.pdf", "apartado": "rgpd" }] });
    assert_eq!(guardar_ronda(&url, &g).await, 204);
    assert_eq!(ronda(&url).await, g);
    assert_eq!(serde_json::from_str::<Value>(&fs::read_to_string(raiz.path().join("ln/ronda.json")).unwrap()).unwrap(), g);
}

#[tokio::test]
async fn la_ronda_de_un_simulacro_mixto_vuelve_con_el_texto_de_cada_pregunta_de_desarrollo() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;
    let g = json!({ "guardada": "2026-11-21T10:51:16.012Z", "ronda": {
        "ids": ["rgpd-001"], "resultados": [], "respuestas": [], "simulacro": true, "limite": 1_795_185_376_012_u64,
        "desarrollo": { "ids": ["rgpd-d1", "rgpd-d2"], "textos": ["El RGPD protege datos.", ""], "hechas": [] } } });
    assert_eq!(guardar_ronda(&url, &g).await, 204);
    assert_eq!(ronda(&url).await, g);
}

#[tokio::test]
async fn una_ronda_mal_formada_no_se_guarda() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;

    for mala in [
        json!({ "guardada": 1_795_183_876_012_u64, "ronda": null }),
        json!({ "guardada": "ayer", "ronda": null }),
        json!({ "guardada": "2026-11-21T10:51:16Z", "ronda": null, "extra": 1 }),
        json!({ "guardada": "2026-11-21T10:51:16Z", "ronda": { "ids": [], "resultados": ["acierto"], "respuestas": [], "simulacro": false, "limite": null } }),
    ] {
        assert!(guardar_ronda(&url, &mala).await.is_client_error(), "{mala}");
    }
    assert!(!raiz.path().join("ln/ronda.json").exists());
}

#[tokio::test]
async fn un_guardado_mas_viejo_no_pisa_la_ronda() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;
    let nuevo = json!({ "guardada": "2026-11-21T10:51:17Z", "ronda": null });

    assert_eq!(guardar_ronda(&url, &nuevo).await, 204);
    let viejo = json!({ "guardada": "2026-11-21T10:51:16Z", "ronda": { "ids": ["rgpd-001"], "resultados": [], "respuestas": [], "simulacro": false, "limite": null } });
    assert_eq!(guardar_ronda(&url, &viejo).await, 204);
    assert_eq!(ronda(&url).await, nuevo);
}

#[tokio::test]
async fn la_ronda_de_una_materia_no_sale_en_otra() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    crear_materia(raiz.path(), "pc", "PC", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;
    let g = json!({ "guardada": "2026-11-21T10:51:17Z", "ronda": { "ids": ["rgpd-001"], "resultados": [], "respuestas": [], "simulacro": false, "limite": null } });

    assert_eq!(guardar_ronda(&url, &g).await, 204);

    let otra: Value = reqwest::get(format!("{url}/pc/api/ronda")).await.unwrap().json().await.unwrap();
    assert_eq!(otra, json!({ "guardada": "1970-01-01T00:00:00Z", "ronda": null }));
    assert!(!raiz.path().join("pc/ronda.json").exists());
}

#[tokio::test]
async fn la_materia_sirve_las_imagenes_de_las_paginas_y_los_pdfs() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let ln = raiz.path().join("ln");
    fs::create_dir(ln.join("paginas")).unwrap();
    fs::create_dir_all(ln.join("pdfs/practicas")).unwrap();
    fs::write(ln.join("paginas/2A _Teoría-7.webp"), "webp").unwrap();
    fs::write(ln.join("pdfs/2A _Teoría.pdf"), "pdf").unwrap();
    let url = arrancar(raiz.path()).await;

    for (ruta, tipo, cuerpo) in
        [("paginas/2A _Teoría-7.webp", "image/webp", "webp"), ("pdfs/2A _Teoría.pdf#page=7", "application/pdf", "pdf")]
    {
        let r = reqwest::get(format!("{url}/ln/{ruta}")).await.unwrap().error_for_status().unwrap();
        assert_eq!(r.headers()["content-type"], tipo);
        assert_eq!(r.text().await.unwrap(), cuerpo);
    }
    for ruta in ["paginas/no-esta.webp", "paginas/..%2Fmateria.json", "otra/materia.json"] {
        assert_eq!(reqwest::get(format!("{url}/ln/{ruta}")).await.unwrap().status(), 404, "{ruta}");
    }
}

async fn notas(url: &str) -> Value {
    reqwest::get(format!("{url}/ln/api/notas")).await.unwrap().error_for_status().unwrap().json().await.unwrap()
}

async fn anotar(url: &str, cuerpo: &Value) -> reqwest::StatusCode {
    reqwest::Client::new().post(format!("{url}/ln/api/notas")).json(cuerpo).send().await.unwrap().status()
}

#[tokio::test]
async fn una_nota_se_guarda_en_notas_json_y_vuelve() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;
    assert_eq!(notas(&url).await, json!({}));

    assert_eq!(anotar(&url, &json!({ "id": "rgpd-001", "texto": "El art. 6" })).await, 204);
    assert_eq!(anotar(&url, &json!({ "id": "rgpd-002", "texto": "Otra" })).await, 204);
    assert_eq!(anotar(&url, &json!({ "id": "rgpd-001", "texto": "El art. 6.1" })).await, 204);
    let esperadas = json!({ "rgpd-001": "El art. 6.1", "rgpd-002": "Otra" });
    assert_eq!(notas(&url).await, esperadas);
    let archivo: Value = serde_json::from_str(&fs::read_to_string(raiz.path().join("ln/notas.json")).unwrap()).unwrap();
    assert_eq!(archivo, esperadas);
}

#[tokio::test]
async fn una_nota_en_blanco_se_borra() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;

    assert_eq!(anotar(&url, &json!({ "id": "rgpd-001", "texto": "El art. 6" })).await, 204);
    assert_eq!(anotar(&url, &json!({ "id": "rgpd-001", "texto": " \n" })).await, 204);
    assert_eq!(notas(&url).await, json!({}));
}

#[tokio::test]
async fn una_nota_mal_formada_no_se_guarda() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;

    for mala in [
        json!({ "id": "rgpd-001" }),
        json!({ "id": "rgpd-001", "texto": 1 }),
        json!({ "id": "rgpd-001", "texto": "x", "extra": 1 }),
        json!([{ "id": "rgpd-001", "texto": "x" }]),
    ] {
        assert!(anotar(&url, &mala).await.is_client_error(), "{mala}");
    }
    assert!(!raiz.path().join("ln/notas.json").exists());
}

#[tokio::test]
async fn la_lista_da_cada_materia_por_su_titulo() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ps", "PS", None);
    crear_materia(raiz.path(), "ln", "LN", None);
    fs::create_dir(raiz.path().join("docs")).unwrap();
    let url = arrancar(raiz.path()).await;
    let lista = || async { reqwest::get(format!("{url}/api/materias")).await.unwrap().json::<Value>().await.unwrap() };

    assert_eq!(lista().await, json!([de_la_lista("ln", "LN", 0), de_la_lista("ps", "PS", 0)]));
    crear_materia(raiz.path(), "asn", "ASN", None);
    assert_eq!(lista().await[0], de_la_lista("asn", "ASN", 0));
}

#[tokio::test]
async fn la_lista_cuenta_las_vencidas_y_sigue_con_un_banco_ilegible() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    crear_materia(raiz.path(), "ps", "PS", Some("["));
    let url = arrancar(raiz.path()).await;
    responder(&url, "ln", &json!([{ "id": "rgpd-001", "ts": "2026-11-21T10:50:00Z", "resultado": "Fallo" }])).await;

    let lista: Value = reqwest::get(format!("{url}/api/materias")).await.unwrap().json().await.unwrap();
    assert_eq!(lista, json!([de_la_lista("ln", "LN", 1), de_la_lista("ps", "PS", 0)]));
}

#[tokio::test]
async fn la_lista_deja_fuera_una_materia_congelada() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ps", "PS", None);
    crear_materia(raiz.path(), "asn", "ASN", None);
    let materia = raiz.path().join("asn/materia.json");
    let mut json: Value = serde_json::from_str(&fs::read_to_string(&materia).unwrap()).unwrap();
    json["congelado"] = json!(true);
    fs::write(&materia, json.to_string()).unwrap();
    let url = arrancar(raiz.path()).await;

    let lista: Value = reqwest::get(format!("{url}/api/materias")).await.unwrap().json().await.unwrap();
    assert_eq!(lista, json!([de_la_lista("ps", "PS", 0)]));
}

#[tokio::test]
async fn una_raiz_sin_materias_sirve_la_interfaz_y_la_lista_vacia() {
    let raiz = Raiz::new();
    let url = arrancar(raiz.path()).await;

    assert_eq!(reqwest::get(format!("{url}/api/materias")).await.unwrap().json::<Value>().await.unwrap(), json!([]));
    assert_eq!(reqwest::get(format!("{url}/")).await.unwrap().text().await.unwrap(), "<div id=\"app\"></div>");
}

#[tokio::test]
async fn un_asset_sale_con_su_tipo_y_uno_que_falta_da_404() {
    let raiz = Raiz::new();
    let url = arrancar(raiz.path()).await;

    let js = reqwest::get(format!("{url}/assets/indice.js")).await.unwrap();
    assert_eq!(js.headers()["content-type"], "text/javascript");
    assert_eq!(reqwest::get(format!("{url}/assets/nada.js")).await.unwrap().status(), 404);
}

#[tokio::test]
async fn el_service_worker_no_se_queda_en_una_cache() {
    let raiz = Raiz::new();
    let url = arrancar(raiz.path()).await;

    let sw = reqwest::get(format!("{url}/sw.js")).await.unwrap();
    assert_eq!((sw.status().as_u16(), &sw.headers()["cache-control"]), (200, &"no-cache".parse().unwrap()));
}

#[tokio::test]
async fn la_lista_va_en_orden_alfabetico_sin_tildes_ni_mayusculas() {
    let raiz = Raiz::new();
    for (carpeta, titulo) in [("z", "Zeta"), ("b", "bases"), ("o", "Óptica"), ("a", "Álgebra"), ("n", "Nubes")] {
        crear_materia(raiz.path(), carpeta, titulo, None);
    }
    let url = arrancar(raiz.path()).await;

    let lista: Value = reqwest::get(format!("{url}/api/materias")).await.unwrap().json().await.unwrap();
    let titulos: Vec<_> = lista.as_array().unwrap().iter().map(|e| e["titulo"].as_str().unwrap()).collect();
    assert_eq!(titulos, ["Álgebra", "bases", "Nubes", "Óptica", "Zeta"]);
}

async fn editar(url: &str, cuerpo: &Value) -> (reqwest::StatusCode, Value) {
    let r = reqwest::Client::new().put(format!("{url}/prueba/api/preguntas")).json(cuerpo).send().await.unwrap();
    (r.status(), r.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn una_pregunta_editada_entra_en_preguntas_json_con_su_id_y_da_los_avisos() {
    let raiz = Raiz::new();
    let dir = crear_prueba(raiz.path());
    let url = arrancar(raiz.path()).await;
    let antes = fs::read_to_string(dir.join("preguntas.json")).unwrap();

    let mut q = inicio(&url, "prueba").await["banco"][2].clone();
    let (pregunta, explicacion) = (q["pregunta"].clone(), q["correcta"]["explicacion"].clone());
    q["pregunta"] = json!("¿Un enunciado editado?");
    q["correcta"]["explicacion"] = json!("Una explicación editada");
    let (estado, informe) = editar(&url, &q).await;
    assert_eq!(estado, 200);
    assert_eq!(informe["errores"], json!([]));
    assert!(informe["avisos"].as_array().unwrap().iter().any(|a| a.as_str().unwrap().contains("menos de 8")), "{informe}");
    let banco = inicio(&url, "prueba").await["banco"].clone();
    assert_eq!(banco[2], q);
    assert_eq!(banco.as_array().unwrap().len(), 4);
    let esperado = antes.replacen(&pregunta.to_string(), "\"¿Un enunciado editado?\"", 1).replacen(
        &explicacion.to_string(),
        "\"Una explicación editada\"",
        1,
    );
    assert_eq!(fs::read_to_string(dir.join("preguntas.json")).unwrap(), esperado);
}

#[tokio::test]
async fn una_edicion_que_rompe_el_banco_no_toca_preguntas_json() {
    let raiz = Raiz::new();
    let dir = crear_prueba(raiz.path());
    let url = arrancar(raiz.path()).await;
    let antes = fs::read_to_string(dir.join("preguntas.json")).unwrap();

    let q = inicio(&url, "prueba").await["banco"][0].clone();
    let con = |campo: &str, valor: Value| {
        let mut m = q.clone();
        m[campo] = valor;
        m
    };
    let sin_explicacion = |campo: &str| {
        let mut m = q.clone();
        let opcion = if campo == "correcta" { &mut m["correcta"] } else { &mut m["distractores"][0] };
        opcion["explicacion"] = json!(" ");
        m
    };
    let mut repetida = q.clone();
    repetida["distractores"][0]["texto"] = q["correcta"]["texto"].clone();
    for (mala, estado, error) in [
        (con("id", json!("no-esta")), 404, ""),
        (con("pregunta", json!("  ")), 422, "el enunciado va en blanco"),
        (sin_explicacion("correcta"), 422, "la correcta no tiene explicación"),
        (sin_explicacion("distractores"), 422, "no tiene explicación"),
        (repetida, 422, "un distractor es la respuesta correcta"),
        (con("distractores", json!([{ "texto": "uno", "explicacion": "una" }])), 422, "solo cambian los textos"),
        (con("concepto", json!("otro")), 422, "solo cambian los textos"),
        (con("extra", json!(1)), 422, ""),
    ] {
        let (codigo, informe) = editar(&url, &mala).await;
        assert_eq!(codigo, estado, "{mala}");
        if !error.is_empty() {
            assert!(informe["errores"].as_array().unwrap().iter().any(|e| e.as_str().unwrap().contains(error)), "{informe}");
        }
    }
    assert_eq!(fs::read_to_string(dir.join("preguntas.json")).unwrap(), antes);
}

#[tokio::test]
async fn la_lista_salta_una_materia_ilegible() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ps", "PS", None);
    fs::create_dir(raiz.path().join("rota")).unwrap();
    fs::write(raiz.path().join("rota/materia.json"), "{").unwrap();
    let url = arrancar(raiz.path()).await;

    let lista: Value = reqwest::get(format!("{url}/api/materias")).await.unwrap().json().await.unwrap();
    assert_eq!(lista, json!([de_la_lista("ps", "PS", 0)]));
}

#[test]
fn comprobar_falla_con_una_materia_rota_o_ilegible() {
    let raiz = Raiz::new();
    crear_prueba(raiz.path());
    let estudiantes = raiz.path().parent().unwrap();
    assert!(servidor::comprobar(estudiantes));
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    assert!(!servidor::comprobar(estudiantes));
    fs::remove_dir_all(raiz.path().join("ln")).unwrap();
    fs::create_dir(raiz.path().join("rota")).unwrap();
    fs::write(raiz.path().join("rota/materia.json"), "{").unwrap();
    assert!(!servidor::comprobar(estudiantes));
    assert!(!servidor::comprobar(&estudiantes.join("no-esta")));
}

#[test]
fn una_copia_lleva_el_banco_y_el_temario_sin_el_historial() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let ln = raiz.path().join("ln");
    fs::create_dir_all(ln.join("pdfs/practicas")).unwrap();
    fs::write(ln.join("pdfs/practicas/a.pdf"), "pdf").unwrap();
    for del_estudiante in ["respuestas.jsonl", "desarrollo.jsonl", "ronda.json", "notas.json"] {
        fs::write(ln.join(del_estudiante), "").unwrap();
    }
    let ana = raiz.path().with_file_name("ana");
    assert!(servidor::copiar(&ln, &ana).unwrap_err().contains("no es la carpeta de un estudiante"));
    fs::create_dir(&ana).unwrap();
    fs::create_dir_all(ana.join(".ln.tmp/pdfs")).unwrap();

    let copia = servidor::copiar(&ln, &ana).unwrap();
    let mut archivos: Vec<_> = fs::read_dir(&copia).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    archivos.sort();
    assert_eq!(archivos, ["materia.json", "pdfs", "preguntas.json"]);
    assert_eq!(fs::read_to_string(copia.join("pdfs/practicas/a.pdf")).unwrap(), "pdf");
    assert_eq!(fs::read_dir(&ana).unwrap().count(), 1);

    fs::write(copia.join("respuestas.jsonl"), "historial de ana").unwrap();
    assert!(servidor::copiar(&ln, &ana).unwrap_err().contains("ya existe"));
    assert_eq!(fs::read_to_string(copia.join("respuestas.jsonl")).unwrap(), "historial de ana");
    assert!(servidor::copiar(raiz.path(), &ana).unwrap_err().contains("no es una materia"));
}

fn crear_prueba(raiz: &Path) -> std::path::PathBuf {
    let origen = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/datos/prueba");
    let dir = raiz.join("prueba");
    fs::create_dir(&dir).unwrap();
    fs::create_dir(dir.join("pdfs")).unwrap();
    for archivo in ["materia.json", "conceptos.json", "preguntas.json", "desarrollo.json", "pdfs/1_Redes.pdf"] {
        fs::copy(origen.join(archivo), dir.join(archivo)).unwrap();
    }
    dir
}

#[tokio::test]
async fn el_inicio_da_los_conceptos_y_el_desarrollo() {
    let raiz = Raiz::new();
    crear_prueba(raiz.path());
    let url = arrancar(raiz.path()).await;

    let inicio = inicio(&url, "prueba").await;
    assert_eq!(inicio["conceptos"].as_array().unwrap().len(), 6);
    assert_eq!(inicio["desarrollo"][0]["forma"], "proceso");
    assert_eq!(
        (&inicio["materia"]["examen"]["preguntas_desarrollo"], &inicio["materia"]["examen"]["pesos"]),
        (&json!(1), &json!({ "test": 5.0, "desarrollo": 5.0 }))
    );
}

#[tokio::test]
async fn una_materia_sin_conceptos_da_las_listas_vacias() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;

    let inicio = inicio(&url, "ln").await;
    assert_eq!((&inicio["conceptos"], &inicio["desarrollo"]), (&json!([]), &json!([])));
}

#[tokio::test]
async fn un_temporal_a_medio_escribir_deja_el_archivo_viejo_entero() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", Some(BANCO_LN));
    let url = arrancar(raiz.path()).await;
    let g = |hora: &str| json!({ "guardada": hora, "ronda": null });
    assert_eq!(guardar_ronda(&url, &g("2026-11-21T10:00:00Z")).await, 204);
    let dir = raiz.path().join("ln");
    let temporales =
        || fs::read_dir(&dir).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with(".tmp")).count();
    assert_eq!(temporales(), 0, "la escritura renombra su temporal");

    fs::write(dir.join(".ronda.json.tmp"), "{\"guardada\": \"2026-11-2").unwrap();
    assert_eq!(ronda(&url).await, g("2026-11-21T10:00:00Z"));

    assert_eq!(guardar_ronda(&url, &g("2026-11-21T11:00:00Z")).await, 204);
    assert_eq!(ronda(&url).await, g("2026-11-21T11:00:00Z"));
    assert_eq!(temporales(), 0);
}

async fn desarrollar(url: &str, cuerpo: &Value) -> reqwest::StatusCode {
    reqwest::Client::new().post(format!("{url}/prueba/api/desarrollo")).json(cuerpo).send().await.unwrap().status()
}

#[tokio::test]
async fn una_linea_de_desarrollo_entra_en_su_historial_una_sola_vez() {
    let raiz = Raiz::new();
    let dir = crear_prueba(raiz.path());
    let url = arrancar(raiz.path()).await;
    let respuesta = json!({ "id": "ssh-d001", "ts": "2026-11-04T12:00:00Z", "texto": "SSH cifra" });
    let correccion =
        json!({ "id": "ssh-d001", "ts": "2026-11-04T12:00:00Z", "nota": "Hard", "corregida": "2026-11-04T12:00:00Z" });
    let otra = json!({ "id": "ssh-d001", "ts": "2026-11-04T12:00:00Z", "nota": "Good", "corregida": "2026-11-05T09:00:00Z" });

    assert_eq!(desarrollar(&url, &json!([respuesta, correccion])).await, 204);
    assert_eq!(desarrollar(&url, &json!([respuesta, correccion, otra])).await, 204);

    assert_eq!(fs::read_to_string(dir.join("desarrollo.jsonl")).unwrap().lines().count(), 3);
    assert_eq!(inicio(&url, "prueba").await["historial_de_desarrollo"], json!([respuesta, correccion, otra]));
    assert!(!dir.join("respuestas.jsonl").exists(), "el desarrollo no toca el historial del test");
}

#[tokio::test]
async fn una_linea_de_desarrollo_mal_formada_no_entra_en_su_historial() {
    let raiz = Raiz::new();
    let dir = crear_prueba(raiz.path());
    let url = arrancar(raiz.path()).await;

    for mala in [
        json!([{ "id": "ssh-d001", "ts": "ayer", "texto": "x" }]),
        json!([{ "id": "ssh-d001", "ts": "2026-11-04T12:00:00Z", "nota": "Easy", "corregida": "2026-11-04T12:00:00Z" }]),
        json!([{ "id": "ssh-d001", "ts": "2026-11-04T12:00:00Z", "nota": "Good" }]),
        json!([{ "id": "ssh-d001", "ts": "2026-11-04T12:00:00Z", "texto": "x", "extra": 1 }]),
        json!([{ "id": "ssh-d001", "ts": "2026-11-04T12:00:00Z", "resultado": "Acierto" }]),
    ] {
        assert!(desarrollar(&url, &mala).await.is_client_error(), "{mala}");
    }
    assert!(!dir.join("desarrollo.jsonl").exists());
    assert_eq!(inicio(&url, "prueba").await["historial_de_desarrollo"], json!([]));
}

#[tokio::test]
async fn un_estudiante_no_llega_a_la_materia_de_otro() {
    let raiz = Raiz::new();
    let otro = raiz.path().parent().unwrap().join("otro");
    fs::create_dir(&otro).unwrap();
    crear_materia(&otro, "ln", "LN", None);
    let url = arrancar(raiz.path()).await;

    for ruta in
        ["ln/api/inicio", "..%2Fotro%2Fln/api/inicio", "%2E%2E/otro/ln/api/inicio", "ln/pdfs/..%2F..%2Fotro%2Fln%2Fmateria.json"]
    {
        assert_eq!(reqwest::get(format!("{url}/{ruta}")).await.unwrap().status(), 404, "{ruta}");
    }
    assert_eq!(reqwest::get(format!("{url}/api/materias")).await.unwrap().json::<Value>().await.unwrap(), json!([]));
}

#[tokio::test]
async fn un_pdf_sube_a_trozos_y_sale_con_sus_paginas() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", None);
    let url = arrancar(raiz.path()).await;
    let cliente = reqwest::Client::new();
    let pdf = fs::read("tests/datos/prueba/pdfs/1_Redes.pdf").unwrap();
    let total = pdf.len();
    let subir = |nombre: &str, desde: usize, total: usize, trozo: &[u8]| {
        let peticion = cliente.put(format!("{url}/ln/pdfs/{nombre}?desde={desde}&total={total}")).body(trozo.to_vec());
        async move { peticion.send().await.unwrap().status().as_u16() }
    };
    let sueltos = || async { reqwest::get(format!("{url}/ln/api/pdfs")).await.unwrap().json::<Value>().await.unwrap() };

    assert_eq!(subir("a%23b.pdf", 0, total, &pdf).await, 400);
    assert_eq!(subir("..%2Fa.pdf", 0, total, &pdf).await, 400);
    assert_eq!(subir("a.txt", 0, total, &pdf).await, 400);
    assert_eq!(subir("a.pdf", 0, 201 << 20, &pdf).await, 413);
    assert_eq!(subir("a.pdf", 0, 5, b"%PDF-").await, 422);

    let (uno, dos) = pdf.split_at(total / 2);
    assert_eq!(subir("Teori%CC%81a.pdf", 0, total, uno).await, 204);
    assert_eq!(subir("Teori%CC%81a.pdf", 5, total, dos).await, 409);
    assert_eq!(sueltos().await, json!([]));
    assert_eq!(subir("Teori%CC%81a.pdf", uno.len(), total, dos).await, 202);
    let mut lista = sueltos().await;
    for _ in 0..600 {
        if lista[0]["estado"]["tipo"] != "Procesando" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        lista = sueltos().await;
    }
    assert_eq!(lista, json!([{ "nombre": "Teoría.pdf", "estado": { "tipo": "Listo" } }]));
    let materia = raiz.path().join("ln");
    assert_eq!(fs::read(materia.join("pdfs/Teoría.pdf")).unwrap(), pdf);
    for pagina in 1..=3 {
        assert!(materia.join(format!("paginas/Teoría-{pagina}.webp")).is_file());
    }
    assert!(materia.join("texto/Teoría.txt").is_file());
    assert_eq!(fs::read_dir(materia.join(".subidas")).unwrap().count(), 0);
    assert_eq!(subir("Teor%C3%ADa.pdf", 0, total, &pdf).await, 409);

    let copia = cliente.put(format!("{url}/ln/pdfs/copia.pdf?desde=0&total={total}")).body(pdf.clone()).send().await.unwrap();
    assert_eq!(copia.status(), 409);
    assert_eq!(copia.text().await.unwrap(), "La materia ya tiene este PDF, con el nombre Teoría.pdf");
    let mut otro = pdf.clone();
    otro.push(b'\n');
    assert_eq!(subir("otro.pdf", 0, otro.len(), &otro).await, 202);
    assert_eq!(subir("copia.pdf", 0, otro.len(), &otro).await, 409);
}

#[tokio::test]
async fn una_subida_que_corta_un_reinicio_sale_como_fallo() {
    let raiz = Raiz::new();
    crear_materia(raiz.path(), "ln", "LN", None);
    let taller = raiz.path().join("ln/.subidas/a.pdf");
    fs::create_dir_all(taller.join("pdfs")).unwrap();
    fs::write(taller.join("pdfs/a.pdf"), "%PDF-").unwrap();
    let url = arrancar(raiz.path()).await;

    let sueltos = || async { reqwest::get(format!("{url}/ln/api/pdfs")).await.unwrap().json::<Value>().await.unwrap() };
    assert_eq!(sueltos().await, json!([{ "nombre": "a.pdf", "estado": { "tipo": "Fallo" } }]));
    assert!(!taller.exists());

    let pdf = fs::read("tests/datos/prueba/pdfs/1_Redes.pdf").unwrap();
    let total = pdf.len();
    let otra = reqwest::Client::new().put(format!("{url}/ln/pdfs/a.pdf?desde=0&total={total}")).body(pdf).send().await.unwrap();
    assert_eq!(otra.status(), 202);
    assert_ne!(sueltos().await[0]["estado"]["tipo"], "Fallo");
}
