# El prototipo del conector MCP con Access

Las notas de `el-prototipo-del-conector-mcp-con-access` (#80). La rama no entra en `main`.

## La configuración de Cloudflare

El túnel, el DNS y la app de Access ya no existen. El identity provider One-time PIN se queda en la cuenta: #82 lo usa.

- Túnel con ingress `prueba-mcp.dibogomez.com` → `http://127.0.0.1:4291`, y un `CNAME` al túnel.
- App de Access `prueba-mcp`:
  - `allowed_idps`: solo One-time PIN, con `auto_redirect_to_identity`.
  - `session_duration`: `30m`.
  - Una política con `javier.fco.dibo.gomez@gmail.com` (Pro) y `javidibo@gmail.com` (free).
  - `oauth_configuration`: DCR con `https://claude.ai/api/mcp/auth_callback`, `allow_any_on_localhost` y `allow_any_on_loopback`, y `grant.session_duration` `30m`.

## Arrancar

El crate lee `ACCESS_EQUIPO`, `ACCESS_AUD`, `PERMITIDOS` (emails separados por comas), `HOST` y `PUERTO`, y escribe una línea por petición: la ruta, el email, el `aud` y el `exp` del JWT, y si trae `Authorization`. `cloudflared tunnel run --token-file <token>` lo publica.

## Lo comprobado

- Sin `Cf-Access-Jwt-Assertion`, el crate responde `401`. Con un JWT de `kid` desconocido, pide el JWKS otra vez y responde `401`.
- `POST /mcp` sin token devuelve `401` con `WWW-Authenticate: Bearer … resource_metadata="https://prueba-mcp.dibogomez.com/.well-known/cloudflare-access-protected-resource/mcp"`.
- `/.well-known/oauth-authorization-server` anuncia `registration_endpoint`, `code_challenge_methods_supported: ["S256"]` y `refresh_token`.
- `GET /` con cabeceras de navegador redirige al login de Access.

## Los resultados por cliente

- **Flujo de Claude Code**, con un script de la stdlib: DCR con `http://localhost:8765/callback`, PKCE S256, consentimiento "Allow" de Access, `access_token` de 900 s y `refresh_token`. `quien_soy` devuelve el email. El refresco da un token nuevo y rota el `refresh_token`.
- **claude.ai web, móvil y Desktop**, con la cuenta Pro: el conector se añade una vez en claude.ai, y las tres apps lo heredan con el mismo token. `quien_soy` devuelve el email Pro.
- **Cuenta free**: conecta y devuelve `javidibo@gmail.com`, con su propio `sub`.
- **El `aud`**: cada JWT, del navegador y de Managed OAuth, lleva el `aud` de la app.
- **El estudiante es el email del login de Access, no la cuenta de Claude**: la cuenta free, en un Chrome con la sesión de Access de la cuenta Pro, recibió el email Pro sin pedir código.
- **La concesión caducada**: el refresco falla en Access y no llega al crate. claude.ai quita las herramientas sin avisar en el chat; solo un icono tachado con un punto naranja lo muestra. La reconexión pide el código OTP y funciona.
- **El refresco de claude.ai a los 15 minutos**, dentro de la concesión, queda sin observar. El refresco del script funciona.
- **`Authorization`**: Access la quita antes del crate.
- **Error 1010**: un cliente sin `User-Agent` de navegador choca con la Browser Integrity Check.
- **La página de login de Access** lleva la marca y los textos de Rebusca: la personalización es de la cuenta, no de la app.
- **Añadir el conector** pasa por Ajustes → Conectores → conector personalizado → la URL. Un conector del directorio de Anthropic se añade con un clic; queda abierto qué pide Anthropic para entrar en él.
