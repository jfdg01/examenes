use std::collections::HashMap;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::routing::get;
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use serde_json::{Value, json};
use tempfile::TempDir;

const CLAVE: &[u8] = include_bytes!("datos/clave.pem");
const JWKS: &str = include_str!("datos/jwks.json");
const AUD: &str = "aud-de-prueba";

struct Equipo {
    url: String,
    descargas: Arc<AtomicUsize>,
}

async fn equipo(lento: bool) -> Equipo {
    let descargas = Arc::new(AtomicUsize::new(0));
    let contador = descargas.clone();
    let certs = get(move || async move {
        contador.fetch_add(1, Ordering::SeqCst);
        if lento {
            tokio::time::sleep(Duration::from_secs(10)).await;
        }
        ([("content-type", "application/json")], JWKS)
    });
    let oyente = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", oyente.local_addr().unwrap());
    let app = axum::Router::new().route("/cdn-cgi/access/certs", certs);
    tokio::spawn(axum::serve(oyente, app).into_future());
    Equipo { url, descargas }
}

#[derive(rust_embed::Embed)]
#[folder = "tests/datos/interfaz"]
struct Interfaz;

async fn arrancar(raiz: &TempDir, equipo: &Equipo) -> String {
    let estudiantes = HashMap::from([("gara@example.com".to_owned(), "gara".to_owned())]);
    let identidad = servidor::Identidad::Access(Box::new(servidor::Access::new(&equipo.url, AUD, estudiantes)));
    let gara = raiz.path().join("gara/ln");
    fs::create_dir_all(&gara).unwrap();
    fs::write(gara.join("materia.json"), include_str!("datos/prueba/materia.json")).unwrap();
    let oyente = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", oyente.local_addr().unwrap());
    tokio::spawn(axum::serve(oyente, servidor::app(raiz.path().to_path_buf(), Interfaz::get, identidad)).into_future());
    url
}

fn ahora() -> i64 {
    jiff::Timestamp::now().as_second()
}

fn jwt(equipo: &Equipo, claims: Value, kid: &str, alg: Algorithm) -> String {
    let mut base = json!({ "iss": equipo.url, "aud": [AUD], "exp": ahora() + 600, "email": "gara@example.com" });
    for (k, v) in claims.as_object().unwrap() {
        if v.is_null() {
            base.as_object_mut().unwrap().remove(k);
        } else {
            base[k] = v.clone();
        }
    }
    let mut cabecera = Header::new(alg);
    cabecera.kid = Some(kid.into());
    let clave = match alg {
        Algorithm::RS256 => EncodingKey::from_rsa_pem(CLAVE).unwrap(),
        _ => EncodingKey::from_secret(JWKS.as_bytes()).unwrap(),
    };
    jsonwebtoken::encode(&cabecera, &base, &clave).unwrap()
}

async fn pedir(url: &str, jwt: Option<&str>) -> reqwest::Response {
    let mut peticion = reqwest::Client::new().get(format!("{url}/api/materias"));
    if let Some(jwt) = jwt {
        peticion = peticion.header("Cf-Access-Jwt-Assertion", jwt);
    }
    peticion.send().await.unwrap()
}

#[tokio::test]
async fn un_jwt_valido_da_las_materias_de_su_estudiante() {
    let (raiz, equipo) = (TempDir::new().unwrap(), equipo(false).await);
    let url = arrancar(&raiz, &equipo).await;

    let mayusculas = jwt(&equipo, json!({ "email": "Gara@Example.com" }), "prueba", Algorithm::RS256);
    let respuesta = pedir(&url, Some(&mayusculas)).await;
    assert_eq!(respuesta.status(), 200);
    assert_eq!(respuesta.json::<Value>().await.unwrap()[0]["carpeta"], "ln");
}

#[tokio::test]
async fn un_jwt_que_falta_o_no_vale_da_401() {
    let (raiz, equipo) = (TempDir::new().unwrap(), equipo(false).await);
    let url = arrancar(&raiz, &equipo).await;

    assert_eq!(pedir(&url, None).await.status(), 401);
    assert_eq!(reqwest::Client::new().post(format!("{url}/mcp")).json(&json!({})).send().await.unwrap().status(), 401);
    let malos = [
        ("caducado", jwt(&equipo, json!({ "exp": ahora() - 120 }), "prueba", Algorithm::RS256)),
        ("sin exp", jwt(&equipo, json!({ "exp": null }), "prueba", Algorithm::RS256)),
        ("otro iss", jwt(&equipo, json!({ "iss": "https://otro.cloudflareaccess.com" }), "prueba", Algorithm::RS256)),
        ("otra aud", jwt(&equipo, json!({ "aud": ["otra"] }), "prueba", Algorithm::RS256)),
        ("HS256", jwt(&equipo, json!({}), "prueba", Algorithm::HS256)),
        ("otro kid", jwt(&equipo, json!({}), "otro", Algorithm::RS256)),
        ("basura", "a.b.c".into()),
    ];
    for (caso, malo) in malos {
        assert_eq!(pedir(&url, Some(&malo)).await.status(), 401, "{caso}");
    }
    let mut firma_cambiada = jwt(&equipo, json!({}), "prueba", Algorithm::RS256);
    let inicio = firma_cambiada.rfind('.').unwrap() + 1;
    let otro = if firma_cambiada[inicio..].starts_with('A') { "B" } else { "A" };
    firma_cambiada.replace_range(inicio..inicio + 1, otro);
    assert_eq!(pedir(&url, Some(&firma_cambiada)).await.status(), 401);
}

#[tokio::test]
async fn un_jwt_caducado_hace_menos_de_un_minuto_vale() {
    let (raiz, equipo) = (TempDir::new().unwrap(), equipo(false).await);
    let url = arrancar(&raiz, &equipo).await;

    let reciente = jwt(&equipo, json!({ "exp": ahora() - 30 }), "prueba", Algorithm::RS256);
    assert_eq!(pedir(&url, Some(&reciente)).await.status(), 200);
}

#[tokio::test]
async fn la_cookie_sin_la_cabecera_da_401() {
    let (raiz, equipo) = (TempDir::new().unwrap(), equipo(false).await);
    let url = arrancar(&raiz, &equipo).await;

    let bueno = jwt(&equipo, json!({}), "prueba", Algorithm::RS256);
    let respuesta = reqwest::Client::new()
        .get(format!("{url}/api/materias"))
        .header("cookie", format!("CF_Authorization={bueno}"))
        .send()
        .await
        .unwrap();
    assert_eq!(respuesta.status(), 401);
}

#[tokio::test]
async fn un_email_sin_estudiante_da_403_con_una_pagina() {
    let (raiz, equipo) = (TempDir::new().unwrap(), equipo(false).await);
    let url = arrancar(&raiz, &equipo).await;

    let extrano = jwt(&equipo, json!({ "email": "nadie@example.com" }), "prueba", Algorithm::RS256);
    let respuesta = reqwest::Client::new().get(&url).header("Cf-Access-Jwt-Assertion", extrano).send().await.unwrap();
    assert_eq!(respuesta.status(), 403);
    assert!(respuesta.text().await.unwrap().contains("no tiene materias"));
}

#[tokio::test]
async fn el_jwks_se_descarga_una_vez_por_minuto_como_mucho() {
    let (raiz, equipo) = (TempDir::new().unwrap(), equipo(false).await);
    let url = arrancar(&raiz, &equipo).await;

    let bueno = jwt(&equipo, json!({}), "prueba", Algorithm::RS256);
    let desconocido = jwt(&equipo, json!({}), "otro", Algorithm::RS256);
    for jwt in [&bueno, &desconocido, &bueno, &desconocido] {
        pedir(&url, Some(jwt)).await;
    }
    assert_eq!(equipo.descargas.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn un_jwks_que_no_responde_da_503() {
    let (raiz, equipo) = (TempDir::new().unwrap(), equipo(true).await);
    let url = arrancar(&raiz, &equipo).await;

    let bueno = jwt(&equipo, json!({}), "prueba", Algorithm::RS256);
    let inicio = std::time::Instant::now();
    assert_eq!(pedir(&url, Some(&bueno)).await.status(), 503);
    assert!(inicio.elapsed() < Duration::from_secs(8));
}

#[test]
fn la_plantilla_de_estudiantes_se_carga() {
    let estudiantes = servidor::leer_estudiantes(include_str!("../estudiantes.ejemplo.toml")).unwrap();
    assert!(!estudiantes.is_empty());
    assert!(estudiantes.keys().all(|email| *email == email.to_lowercase()));
}

#[test]
fn un_email_repetido_o_un_nombre_que_no_es_carpeta_no_se_carga() {
    let repetido = "[a]\nemails = [\"x@example.com\"]\n[b]\nemails = [\"X@example.com\"]\n";
    assert!(servidor::leer_estudiantes(repetido).unwrap_err().contains("x@example.com"));
    for nombre in ["\"..\"", "\".oculto\"", "\"a/b\""] {
        let texto = format!("[{nombre}]\nemails = [\"x@example.com\"]\n");
        assert!(servidor::leer_estudiantes(&texto).is_err(), "{nombre}");
    }
}

#[tokio::test]
async fn la_salud_responde_sin_jwt() {
    let (raiz, equipo) = (TempDir::new().unwrap(), equipo(false).await);
    let url = arrancar(&raiz, &equipo).await;

    assert_eq!(reqwest::get(format!("{url}/salud")).await.unwrap().status(), 200);
}

async fn con_llave(url: &str, llave: &str, herramienta: &str, entrada: Value) -> reqwest::Response {
    let peticion = reqwest::Client::new().post(format!("{url}/claude/{herramienta}")).bearer_auth(llave);
    peticion.json(&entrada).send().await.unwrap()
}

#[tokio::test]
async fn una_llave_abre_solo_su_materia() {
    let (raiz, equipo) = (TempDir::new().unwrap(), equipo(false).await);
    let url = arrancar(&raiz, &equipo).await;
    let ps = raiz.path().join("gara/ps");
    fs::create_dir_all(&ps).unwrap();
    fs::write(
        ps.join("materia.json"),
        include_str!("datos/prueba/materia.json").replace("\"titulo\": \"", "\"titulo\": \"Ajena "),
    )
    .unwrap();
    let crear = || reqwest::Client::new().post(format!("{url}/ln/api/llave"));
    let bueno = jwt(&equipo, json!({}), "prueba", Algorithm::RS256);

    assert_eq!(crear().send().await.unwrap().status(), 401);
    assert_eq!(con_llave(&url, "falsa", "leer_materia", json!({})).await.status(), 401);
    let vieja: String = crear().header("Cf-Access-Jwt-Assertion", &bueno).send().await.unwrap().json().await.unwrap();
    let suya = con_llave(&url, &vieja, "leer_materia", json!({})).await;
    assert_eq!(suya.status(), 200);
    let suya = suya.text().await.unwrap();
    assert!(!suya.contains("Ajena"));
    assert_eq!(con_llave(&url, &vieja, "leer_materia", json!({ "materia": "ps" })).await.text().await.unwrap(), suya);
    assert_eq!(con_llave(&url, &vieja, "crear_materia", json!({})).await.status(), 422);
    assert_eq!(reqwest::Client::new().get(format!("{url}/api/materias")).bearer_auth(&vieja).send().await.unwrap().status(), 401);

    let nueva: String = crear().header("Cf-Access-Jwt-Assertion", &bueno).send().await.unwrap().json().await.unwrap();
    assert_eq!(con_llave(&url, &vieja, "leer_materia", json!({})).await.status(), 401);
    let llaves = raiz.path().join("llaves.json");
    let mut guardadas: Value = serde_json::from_str(&fs::read_to_string(&llaves).unwrap()).unwrap();
    guardadas[&nueva]["caduca"] = json!("2020-01-01T00:00:00Z");
    fs::write(&llaves, guardadas.to_string()).unwrap();
    assert_eq!(con_llave(&url, &nueva, "leer_materia", json!({})).await.status(), 401);
}
