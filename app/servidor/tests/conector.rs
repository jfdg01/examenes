use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tempfile::TempDir;

#[derive(rust_embed::Embed)]
#[folder = "tests/datos/interfaz"]
struct Interfaz;

struct Prueba {
    _raiz: TempDir,
    gara: PathBuf,
    url: String,
}

async fn arrancar() -> Prueba {
    let raiz = TempDir::new().unwrap();
    let gara = raiz.path().join("gara");
    let prueba = gara.join("prueba");
    fs::create_dir_all(prueba.join("pdfs")).unwrap();
    let datos = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/datos/prueba");
    for archivo in ["materia.json", "conceptos.json", "preguntas.json", "desarrollo.json", "pdfs/1_Redes.pdf"] {
        fs::copy(datos.join(archivo), prueba.join(archivo)).unwrap();
    }
    let oyente = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/mcp", oyente.local_addr().unwrap());
    let app = servidor::app(raiz.path().to_path_buf(), Interfaz::get, servidor::Identidad::Fija("gara".into()));
    tokio::spawn(axum::serve(oyente, app).into_future());
    Prueba { _raiz: raiz, gara, url }
}

impl Prueba {
    async fn pedir(&self, metodo: &str, params: Value) -> Value {
        reqwest::Client::new()
            .post(&self.url)
            .header("accept", "application/json, text/event-stream")
            .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": metodo, "params": params }))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()["result"]
            .take()
    }

    async fn llamar(&self, herramienta: &str, argumentos: Value) -> Result<String, String> {
        let resultado = self.pedir("tools/call", json!({ "name": herramienta, "arguments": argumentos })).await;
        let texto = resultado["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{resultado}")).to_owned();
        if resultado["isError"] == json!(true) { Err(texto) } else { Ok(texto) }
    }

    async fn datos(&self, herramienta: &str, argumentos: Value) -> Value {
        serde_json::from_str(&self.llamar(herramienta, argumentos).await.unwrap()).unwrap()
    }

    async fn version(&self, apartado: &str) -> Value {
        self.datos("leer_banco", json!({ "materia": "prueba", "apartado": apartado, "tipo": "test" })).await["version"].take()
    }

    async fn guardar(&self, apartado: &str, campos: Value) -> Result<Value, String> {
        let mut argumentos = json!({ "materia": "prueba", "apartado": apartado, "version": self.version(apartado).await });
        argumentos.as_object_mut().unwrap().extend(campos.as_object().unwrap().clone());
        self.llamar("guardar_apartado", argumentos).await.map(|texto| serde_json::from_str(&texto).unwrap())
    }

    fn leer(&self, archivo: &str) -> String {
        fs::read_to_string(self.gara.join("prueba").join(archivo)).unwrap()
    }
}

fn pregunta(concepto: &str, enunciado: &str) -> Value {
    json!({
        "concepto": concepto,
        "pregunta": enunciado,
        "correcta": { "texto": "El puerto 22", "explicacion": "Es el puerto que IANA asigna a SSH." },
        "distractores": [
            { "texto": "El puerto 23", "explicacion": "Es el de Telnet." },
            { "texto": "El puerto 25", "explicacion": "Es el de SMTP." },
            { "texto": "El puerto 80", "explicacion": "Es el de HTTP." }
        ]
    })
}

#[tokio::test]
async fn el_cliente_recibe_las_instrucciones_y_las_herramientas() {
    let p = arrancar().await;
    let inicio = p
        .pedir(
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "prueba", "version": "1" } }),
        )
        .await;
    let instrucciones = inicio["instructions"].as_str().unwrap();
    assert!(instrucciones.chars().count() <= 4096);
    let lista = p.pedir("tools/list", json!({})).await;
    let nombres: Vec<_> = lista["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(nombres.len(), 9, "{nombres:?}");

    for (tipo, regla) in [
        ("conceptos", "Una sigla cita la primera página"),
        ("test", "3 preguntas por concepto"),
        ("desarrollo", "La elección de las candidatas"),
    ] {
        let guia = p.llamar("leer_guia", json!({ "tipo": tipo })).await.unwrap();
        assert!(guia.contains(regla) && guia.contains("## Las reglas") && !guia.contains("## El borrador"), "{guia}");
    }
}

#[tokio::test]
async fn una_materia_se_lee_con_sus_paginas_y_sus_cuentas() {
    let p = arrancar().await;
    fs::write(p.gara.join("prueba/README.md"), "El profesor marcó SSH.").unwrap();
    assert_eq!(p.datos("listar_materias", json!({})).await, json!([{ "materia": "prueba", "titulo": "Prueba" }]));
    let m = p.datos("leer_materia", json!({ "materia": "prueba" })).await;
    assert_eq!(m["profesor"], "El profesor marcó SSH.");
    assert_eq!(m["paginas_de_cada_pdf"], json!({ "1_Redes.pdf": 3 }));
    assert_eq!((&m["apartados"][1]["apartado"], &m["apartados"][1]["test"]), (&json!("tls"), &json!(4)));

    let texto = |desde, hasta| json!({ "materia": "prueba", "pdf": "1_Redes.pdf", "desde": desde, "hasta": hasta });
    let dos = p.llamar("leer_texto", texto(2, 9)).await.unwrap();
    assert!(dos.starts_with("== Página 2 de 3 ==") && dos.contains("== Página 3 de 3 ==\n(sin texto"), "{dos}");
    assert!(p.llamar("leer_texto", texto(4, 5)).await.is_err());

    let pagina = json!({ "materia": "prueba", "pdf": "1_Redes.pdf", "pagina": 1 });
    assert!(p.llamar("ver_pagina", pagina.clone()).await.is_err());
    fs::create_dir(p.gara.join("prueba/paginas")).unwrap();
    fs::write(p.gara.join("prueba/paginas/1_Redes-1.webp"), "webp").unwrap();
    let imagen = p.pedir("tools/call", json!({ "name": "ver_pagina", "arguments": pagina })).await;
    assert_eq!(imagen["content"][0], json!({ "type": "image", "data": "d2VicA==", "mimeType": "image/webp" }));

    for fuera in ["../prueba", "no-esta", ""] {
        assert!(p.llamar("leer_materia", json!({ "materia": fuera })).await.is_err());
    }
    let mut fuera = texto(1, 1);
    fuera["pdf"] = json!("../materia.json");
    assert!(p.llamar("leer_texto", fuera).await.is_err());
}

#[tokio::test]
async fn una_tanda_pone_ids_libres_y_deja_copia_y_registro() {
    let p = arrancar().await;
    let antes = p.leer("preguntas.json");
    let respuesta = json!({ "ts": "2026-12-20T10:00:00Z", "id": "ssh-004", "resultado": "Acierto" });
    fs::write(p.gara.join("prueba/respuestas.jsonl"), format!("{respuesta}\n")).unwrap();

    let nuevas: Vec<_> = (1..=3).map(|n| pregunta("ssh-puerto", &format!("¿En qué puerto escucha SSH, ángulo {n}?"))).collect();
    let hecho = p.guardar("ssh", json!({ "test": nuevas })).await.unwrap();
    assert_eq!(hecho["test"], json!(["ssh-005", "ssh-006", "ssh-007"]));
    assert_eq!(hecho["version"], p.version("ssh").await);

    let editado = p.guardar("ssh", json!({ "test": [{ "id": "ssh-006", "pregunta": "¿Cuál es el puerto de SSH?" }] })).await;
    assert_eq!(editado.unwrap()["test"], json!(["ssh-006"]));
    let banco: Value = serde_json::from_str(&p.leer("preguntas.json")).unwrap();
    let q = banco.as_array().unwrap().iter().find(|q| q["id"] == "ssh-006").unwrap();
    assert_eq!((&q["pregunta"], &q["correcta"]["texto"]), (&json!("¿Cuál es el puerto de SSH?"), &json!("El puerto 22")));

    let mut copias: Vec<_> = fs::read_dir(p.gara.join("prueba/anteriores")).unwrap().map(|e| e.unwrap().path()).collect();
    copias.sort();
    assert_eq!(copias.len(), 2);
    assert_eq!(fs::read_to_string(&copias[0]).unwrap(), antes);
    let registro: Vec<Value> = p.leer("registro.jsonl").lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!((&registro[0]["quien"], &registro[0]["herramienta"]), (&json!("gara"), &json!("guardar_apartado")));
    assert_eq!((registro[0]["antes"].as_array().unwrap().len(), registro[0]["despues"].as_array().unwrap().len()), (0, 3));
    assert_eq!((registro[1]["antes"].as_array().unwrap().len(), registro[1]["despues"].as_array().unwrap().len()), (1, 1));
}

#[tokio::test]
async fn una_tanda_mala_no_cambia_nada() {
    let p = arrancar().await;
    let antes = (p.leer("conceptos.json"), p.leer("preguntas.json"), p.leer("desarrollo.json"));
    let buena = pregunta("ssh-puerto", "¿En qué puerto escucha SSH?");
    let con = |campo: &str, valor: Value| {
        let mut q = buena.clone();
        q[campo] = valor;
        q
    };
    for (campos, error) in [
        (json!({ "test": [buena, con("concepto", json!("no-esta"))] }), "no-esta"),
        (json!({ "test": [con("id", json!("ssh-900"))] }), "ssh-900"),
        (json!({ "test": [con("apartado", json!("tls"))] }), "tls"),
        (json!({ "test": [{ "id": "tls-001", "pregunta": "¿Otra?" }] }), "tls-001"),
        (json!({ "test": [con("distractores", json!([]))] }), "ssh-001"),
        (
            json!({ "conceptos": [{ "id": "tls-otro", "idea": "x", "fuente": { "pdf": "1_Redes.pdf", "pagina": 1 } }] }),
            "tls-otro",
        ),
        (json!({ "borrar": ["ssh-puerto"] }), "ssh-puerto"),
        (json!({ "borrar": ["tls-001"] }), "tls-001"),
    ] {
        let fallo = p.guardar("ssh", campos.clone()).await.unwrap_err();
        assert!(fallo.contains(error), "{campos}: {fallo}");
    }
    let vieja = json!({ "materia": "prueba", "apartado": "ssh", "version": "0", "test": [buena] });
    assert!(p.llamar("guardar_apartado", vieja).await.unwrap_err().contains("Ha cambiado"));
    let fuera = json!({ "materia": "prueba", "apartado": "no-esta", "version": "0" });
    assert!(p.llamar("guardar_apartado", fuera).await.unwrap_err().contains("no-esta"));
    assert_eq!((p.leer("conceptos.json"), p.leer("preguntas.json"), p.leer("desarrollo.json")), antes);
    assert!(!p.gara.join("prueba/registro.jsonl").exists());
}

#[tokio::test]
async fn borrar_respeta_la_sesion_a_medias() {
    let p = arrancar().await;
    let ronda = json!({
        "guardada": "2026-12-20T10:00:00Z",
        "ronda": { "ids": ["tls-002"], "resultados": [], "respuestas": [], "simulacro": false, "repaso": false, "limite": null },
        "seleccion": null
    });
    fs::write(p.gara.join("prueba/ronda.json"), ronda.to_string()).unwrap();
    assert!(p.guardar("tls", json!({ "borrar": ["tls-002"] })).await.unwrap_err().contains("a medias"));
    assert!(p.guardar("tls", json!({ "borrar": ["tls-003"] })).await.unwrap_err().contains("2 preguntas"));
    let otra = pregunta("tls-certificado", "¿En qué puerto escucha SSH?");
    let hecho = p.guardar("tls", json!({ "borrar": ["tls-003"], "test": [otra] })).await.unwrap();
    assert_eq!(hecho["test"], json!(["tls-005"]));
    assert!(!p.leer("preguntas.json").contains("tls-003"));
}

#[tokio::test]
async fn una_materia_nueva_nace_vacia_y_recibe_su_temario() {
    let p = arrancar().await;
    let crear = |materia: &str| json!({ "materia": materia, "titulo": "Redes", "examen": { "opciones": 4 } });
    for malo in ["", "Redes", "a/b", "..", "api", "mcp", "prueba"] {
        assert!(p.llamar("crear_materia", crear(malo)).await.is_err(), "{malo}");
    }
    let nueva = p.datos("crear_materia", crear("redes-2")).await;
    fs::create_dir(p.gara.join("redes-2/pdfs")).unwrap();
    fs::copy(p.gara.join("prueba/pdfs/1_Redes.pdf"), p.gara.join("redes-2/pdfs/1_Redes.pdf")).unwrap();

    let temario = |version: &Value, pdf: &str| {
        json!({
            "materia": "redes-2",
            "version": version,
            "pdfs": { pdf: { "nombre": "Redes", "apartados": ["ssh"] } },
            "apartados": { "ssh": "SSH" },
            "sin_pregunta": { pdf: { "3": "bibliografía" } }
        })
    };
    assert!(p.llamar("guardar_temario", temario(&nueva["version"], "no-esta.pdf")).await.is_err());
    let hecho = p.datos("guardar_temario", temario(&nueva["version"], "1_Redes.pdf")).await;
    let m = p.datos("leer_materia", json!({ "materia": "redes-2" })).await;
    assert_eq!((&m["version"], &m["materia"]["titulo"]), (&hecho["version"], &json!("Redes")));
    assert_eq!(m["apartados"][0]["conceptos"], 0);
    assert!(p.llamar("guardar_temario", temario(&nueva["version"], "1_Redes.pdf")).await.unwrap_err().contains("Ha cambiado"));
}

#[tokio::test]
async fn una_materia_congelada_se_lee_y_no_se_escribe() {
    let p = arrancar().await;
    let congelada = p.leer("materia.json").replace("\"congelado\": false", "\"congelado\": true");
    fs::write(p.gara.join("prueba/materia.json"), congelada).unwrap();
    assert!(p.guardar("ssh", json!({})).await.unwrap_err().contains("congelada"));
}
