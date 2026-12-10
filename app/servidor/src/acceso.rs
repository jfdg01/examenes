use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{Algorithm, DecodingKey, Validation};

// ADR-0016
pub struct Access {
    certs: String,
    validacion: Validation,
    estudiantes: HashMap<String, String>,
    cliente: reqwest::Client,
    claves: tokio::sync::Mutex<Option<(Instant, JwkSet)>>,
}

#[derive(serde::Deserialize)]
struct Claims {
    email: String,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Entrada {
    emails: Vec<String>,
}

pub fn leer_estudiantes(texto: &str) -> Result<HashMap<String, String>, String> {
    let entradas: BTreeMap<String, Entrada> = toml::from_str(texto).map_err(|e| e.to_string())?;
    let mut estudiantes = HashMap::new();
    for (nombre, entrada) in entradas {
        if !crate::un_nombre(&nombre) {
            return Err(format!("`{nombre}` no es un nombre de carpeta"));
        }
        for email in entrada.emails {
            let email = email.to_lowercase();
            if let Some(otro) = estudiantes.insert(email.clone(), nombre.clone()) {
                return Err(format!("{email} sale en {otro} y en {nombre}"));
            }
        }
    }
    Ok(estudiantes)
}

const MINUTO: Duration = Duration::from_secs(60);

impl Access {
    pub fn new(equipo: &str, aud: &str, estudiantes: HashMap<String, String>) -> Self {
        let equipo = equipo.trim_end_matches('/');
        let mut validacion = Validation::new(Algorithm::RS256);
        validacion.set_issuer(&[equipo]);
        validacion.set_audience(&[aud]);
        validacion.set_required_spec_claims(&["exp", "iss", "aud"]);
        validacion.leeway = 60;
        Access {
            certs: format!("{equipo}/cdn-cgi/access/certs"),
            validacion,
            estudiantes,
            cliente: reqwest::Client::builder().timeout(Duration::from_secs(5)).build().expect("el cliente de HTTP"),
            claves: Default::default(),
        }
    }

    pub(crate) async fn estudiante(&self, cabeceras: &HeaderMap) -> Result<String, Response> {
        let no = || StatusCode::UNAUTHORIZED.into_response();
        let jwt = cabeceras.get("cf-access-jwt-assertion").and_then(|v| v.to_str().ok()).ok_or_else(no)?;
        let kid = jsonwebtoken::decode_header(jwt).map_err(|_| no())?.kid.ok_or_else(no)?;
        let clave = self.clave(&kid).await?.ok_or_else(no)?;
        let datos = jsonwebtoken::decode::<Claims>(jwt, &clave, &self.validacion).map_err(|_| no())?;
        self.estudiantes.get(&datos.claims.email.to_lowercase()).cloned().ok_or_else(sin_estudiante)
    }

    async fn clave(&self, kid: &str) -> Result<Option<DecodingKey>, Response> {
        let mut claves = self.claves.lock().await;
        let reciente = claves.as_ref().is_some_and(|(cuando, _)| cuando.elapsed() < MINUTO);
        let en = |set: &JwkSet| set.find(kid).and_then(|jwk| DecodingKey::from_jwk(jwk).ok());
        if let Some(clave) = claves.as_ref().and_then(|(_, set)| en(set)) {
            return Ok(Some(clave));
        }
        if reciente {
            return Ok(None);
        }
        let set = self.descargar().await.map_err(|_| StatusCode::SERVICE_UNAVAILABLE.into_response())?;
        let clave = en(&set);
        *claves = Some((Instant::now(), set));
        Ok(clave)
    }

    async fn descargar(&self) -> reqwest::Result<JwkSet> {
        self.cliente.get(&self.certs).send().await?.error_for_status()?.json().await
    }
}

fn sin_estudiante() -> Response {
    (
        StatusCode::FORBIDDEN,
        Html(
            "<!doctype html><meta charset=\"utf-8\"><title>Sin materias</title>\
             <p>Este email no tiene materias.</p>\
             <p><a href=\"/cdn-cgi/access/logout\">Entra con otro email</a>, o escribe a quien te dio acceso.</p>",
        ),
    )
        .into_response()
}
