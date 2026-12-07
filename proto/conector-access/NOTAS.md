# El prototipo del conector MCP con Access

Las notas de `el-prototipo-del-conector-mcp-con-access` (#80). La rama no entra en `main`.

## Lo que hay en Cloudflare

- Túnel `prueba-mcp`, `00a04c12-d725-4607-9ac2-958af0788804`, con ingress `prueba-mcp.dibogomez.com` → `http://127.0.0.1:4291`.
- DNS `CNAME prueba-mcp`, registro `95894c849dd732ad3f686ad139ffd540` de la zona `0c26f9d8372617352c539a8d226d27d6`.
- Identity provider One-time PIN, `1428760b-42fb-4c02-91b9-ebfc411b8269`. Se queda en la cuenta: #82 lo usa.
- App de Access `prueba-mcp`, `a5db876d-3172-4616-bda0-6f6af591bf61`, con `aud` `cd356276a31b898a8e082fc825e64a3400bbca6b7d78f7b5f0afeb11a7b04f8c`:
  - `allowed_idps`: solo One-time PIN, con `auto_redirect_to_identity`.
  - `session_duration`: `30m`.
  - Política `Cuentas del dueño`, `71465bd8-2379-4445-b218-acc4c77f1ffe`, con los emails permitidos.
  - `oauth_configuration`: DCR con `https://claude.ai/api/mcp/auth_callback`, `allow_any_on_localhost` y `allow_any_on_loopback`, y `grant.session_duration` `30m`.

## Arrancar

El token del túnel vive en `~/.local/state/prueba-mcp/token`, fuera del repo.

```
cd proto/conector-access && cargo build
nohup env ACCESS_EQUIPO=https://dibogomez.cloudflareaccess.com ACCESS_AUD=cd356276a31b898a8e082fc825e64a3400bbca6b7d78f7b5f0afeb11a7b04f8c PERMITIDOS=<email>,<email> HOST=prueba-mcp.dibogomez.com PUERTO=4291 ./target/debug/conector-access > ~/.local/state/prueba-mcp/servidor.log 2>&1 &
nohup cloudflared tunnel --no-autoupdate run --token-file ~/.local/state/prueba-mcp/token > ~/.local/state/prueba-mcp/cloudflared.log 2>&1 &
```

`servidor.log` escribe una línea por petición: la ruta, el email, el `aud` y el `exp` del JWT, y si trae `Authorization`.

## Lo comprobado

- Sin `Cf-Access-Jwt-Assertion`, el crate responde `401`. Con un JWT de `kid` desconocido, pide el JWKS otra vez y responde `401`.
- `POST /mcp` sin token devuelve `401` con `WWW-Authenticate: Bearer … resource_metadata="https://prueba-mcp.dibogomez.com/.well-known/cloudflare-access-protected-resource/mcp"`.
- `/.well-known/oauth-authorization-server` anuncia `registration_endpoint`, `code_challenge_methods_supported: ["S256"]` y `refresh_token`.
- `GET /` con cabeceras de navegador redirige al login de Access.

## Los resultados por cliente

Cada cliente, con la cuenta Pro y con la free: ¿conecta, devuelve el email correcto, renueva el token a los 15 minutos, y qué pasa al caducar la sesión de 30 minutos?

## Borrar al acabar

El túnel, el registro DNS y la app de Access se borran con el MCP de Cloudflare, por sus ids. Después se borra `~/.local/state/prueba-mcp/`.
