mod acceso;

use std::sync::Arc;

use acceso::{Acceso, Email};
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Router, routing::get};
use rmcp::handler::server::tool::Extension as ExtensionMcp;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{tool, tool_router};

struct Estado {
    acceso: Acceso,
    permitidos: Vec<String>,
}

#[derive(Clone)]
struct Conector;

#[tool_router(server_handler)]
impl Conector {
    #[tool(description = "Devuelve el email del estudiante que llama, según Cloudflare Access.")]
    async fn quien_soy(&self, ExtensionMcp(partes): ExtensionMcp<axum::http::request::Parts>) -> String {
        match partes.extensions.get::<Email>() {
            Some(Email(email)) => email.clone(),
            None => "sin email".into(),
        }
    }
}

async fn identidad(State(estado): State<Arc<Estado>>, mut peticion: Request, siguiente: Next) -> Response {
    let ruta = peticion.uri().path().to_owned();
    let metodo = peticion.method().clone();
    let tiene_bearer = peticion.headers().contains_key("authorization");
    let Some(token) = peticion
        .headers()
        .get("cf-access-jwt-assertion")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
    else {
        println!("{metodo} {ruta} sin Cf-Access-Jwt-Assertion (authorization: {tiene_bearer})");
        return (StatusCode::UNAUTHORIZED, "sin JWT de Access").into_response();
    };
    let claims = match estado.acceso.validar(&token).await {
        Ok(claims) => claims,
        Err(error) => {
            println!("{metodo} {ruta} JWT rechazado: {error}");
            return (StatusCode::UNAUTHORIZED, "JWT de Access no válido").into_response();
        }
    };
    println!(
        "{metodo} {ruta} email={:?} sub={:?} aud={} exp={} (authorization: {tiene_bearer})",
        claims.email, claims.sub, claims.aud, claims.exp
    );
    let Some(email) = claims.email.filter(|e| estado.permitidos.contains(&e.to_lowercase())) else {
        return (StatusCode::FORBIDDEN, "email sin estudiante").into_response();
    };
    peticion.extensions_mut().insert(Email(email));
    siguiente.run(peticion).await
}

async fn inicio(Extension(Email(email)): Extension<Email>) -> String {
    format!("Hola, {email}\n")
}

fn variable(nombre: &str) -> String {
    std::env::var(nombre).unwrap_or_else(|_| panic!("falta {nombre}"))
}

#[tokio::main]
async fn main() {
    let estado = Arc::new(Estado {
        acceso: Acceso::new(variable("ACCESS_EQUIPO"), variable("ACCESS_AUD")),
        permitidos: variable("PERMITIDOS").split(',').map(|e| e.trim().to_lowercase()).collect(),
    });
    let host = variable("HOST");
    let mcp = StreamableHttpService::new(
        || Ok(Conector),
        Arc::new(NeverSessionManager::default()),
        StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_allowed_hosts([host]),
    );
    let app = Router::new()
        .route("/", get(inicio))
        .nest_service("/mcp", mcp)
        .layer(middleware::from_fn_with_state(estado.clone(), identidad));
    let puerto = variable("PUERTO");
    let escucha = tokio::net::TcpListener::bind(format!("127.0.0.1:{puerto}")).await.unwrap();
    println!("escucha en 127.0.0.1:{puerto}");
    axum::serve(escucha, app).await.unwrap();
}
