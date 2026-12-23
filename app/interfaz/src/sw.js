// ADR-0002
const INTERFAZ = `interfaz-${VERSION}`;
const DATOS = "datos";
const ESPERA = 4000;

addEventListener("install", (e) => {
  skipWaiting();
  e.waitUntil(Promise.all([llenar(INTERFAZ, ["/", ...ARCHIVOS]), llenar(DATOS, ["/api/materias"])]));
});

const llenar = async (cache, rutas) => (await caches.open(cache)).addAll(rutas);

addEventListener("activate", (e) => e.waitUntil(activar()));

async function activar() {
  const viejas = (await caches.keys()).filter((k) => k !== INTERFAZ && k !== DATOS);
  await Promise.all(viejas.map((k) => caches.delete(k)));
  await clients.claim();
}

addEventListener("fetch", (e) => {
  const { pathname, origin } = new URL(e.request.url);
  if (e.request.method !== "GET" || origin !== location.origin) return;
  if (ARCHIVOS.includes(pathname)) return e.respondWith(caches.match(pathname).then((copia) => copia ?? fetch(e.request)));
  if (e.request.mode === "navigate") {
    if (pathname.endsWith("/")) e.respondWith(primeroLaRed(fetch(e.request), caches.match("/")));
    return;
  }
  if (!pathname.includes("/api/") && !pathname.includes("/paginas/")) return;
  const red = fetch(e.request);
  e.waitUntil(red.then(guardar(e.request), () => {}));
  e.respondWith(primeroLaRed(red, copiaDe(e.request)));
});

const guardar = (peticion) => (r) => {
  if (r.status !== 200) return;
  const copia = r.clone();
  return caches.open(DATOS).then((c) => c.put(peticion, copia));
};

async function copiaDe(peticion) {
  const copia = await (await caches.open(DATOS)).match(peticion);
  if (!copia) return;
  const cabeceras = new Headers(copia.headers);
  cabeceras.set("x-sin-red", "1");
  return new Response(copia.body, { headers: cabeceras });
}

async function primeroLaRed(red, copia) {
  const guardada = await copia;
  if (!guardada) return red;
  const tarde = new Promise((r) => setTimeout(r, ESPERA, guardada));
  const pronto = red.then((r) => (r.status >= 500 ? guardada : r), () => guardada);
  return Promise.race([pronto, tarde]);
}
