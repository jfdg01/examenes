use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use serde::Deserialize;
use tokio::sync::RwLock;

#[derive(Clone, Debug)]
pub struct Email(pub String);

#[derive(Deserialize, Debug)]
pub struct Claims {
    pub email: Option<String>,
    pub aud: serde_json::Value,
    pub exp: u64,
    pub sub: Option<String>,
}

pub struct Acceso {
    equipo: String,
    aud: String,
    claves: RwLock<JwkSet>,
    http: reqwest::Client,
}

impl Acceso {
    pub fn new(equipo: String, aud: String) -> Self {
        Self {
            equipo,
            aud,
            claves: RwLock::new(JwkSet { keys: vec![] }),
            http: reqwest::Client::new(),
        }
    }

    async fn pedir_claves(&self) -> Result<(), String> {
        let url = format!("{}/cdn-cgi/access/certs", self.equipo);
        let set: JwkSet = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("JWKS: {e}"))?
            .json()
            .await
            .map_err(|e| format!("JWKS: {e}"))?;
        *self.claves.write().await = set;
        Ok(())
    }

    async fn clave(&self, kid: &str) -> Result<DecodingKey, String> {
        if let Some(jwk) = self.claves.read().await.find(kid) {
            return DecodingKey::from_jwk(jwk).map_err(|e| e.to_string());
        }
        self.pedir_claves().await?;
        let claves = self.claves.read().await;
        let jwk = claves.find(kid).ok_or(format!("kid desconocido: {kid}"))?;
        DecodingKey::from_jwk(jwk).map_err(|e| e.to_string())
    }

    pub async fn validar(&self, token: &str) -> Result<Claims, String> {
        let cabecera = decode_header(token).map_err(|e| e.to_string())?;
        let kid = cabecera.kid.ok_or("JWT sin kid")?;
        let clave = self.clave(&kid).await?;
        let mut validacion = Validation::new(Algorithm::RS256);
        validacion.set_audience(&[&self.aud]);
        validacion.set_issuer(&[&self.equipo]);
        validacion.set_required_spec_claims(&["exp", "iss", "aud"]);
        decode::<Claims>(token, &clave, &validacion)
            .map(|datos| datos.claims)
            .map_err(|e| e.to_string())
    }
}
