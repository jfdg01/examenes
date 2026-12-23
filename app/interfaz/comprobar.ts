import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium, type Page } from "playwright";

for (const [comando, args] of [["cargo", ["build", "-q", "-p", "servidor"]], ["npm", ["run", "build"]]] as const) {
  if (spawnSync(comando, args, { stdio: "inherit" }).status !== 0) {
    console.error(`${comando} ${args.join(" ")} falla`);
    process.exit(1);
  }
}

const estudiantes = mkdtempSync(join(tmpdir(), "estudiantes-"));
const raiz = join(estudiantes, "gara");
mkdirSync(raiz);
const base = JSON.parse(readFileSync(join("prueba", "materia.json"), "utf8"));
const mixtas = { ...base, examen: { ...base.examen, preguntas_desarrollo: 2, pesos: { test: 5, desarrollo: 5 } } };
const conFecha = { ...base, examen: { ...base.examen, fecha: new Date(Date.now() + 10 * 86_400_000).toISOString().slice(0, 10) } };
const materias = ["movil", "pc", "lista-movil", "lista-pc", "desarrollo-movil", "desarrollo-pc", "red", "red-desarrollo", "ronda", "blanco", "sin-examen", "teclas", "repaso", "avion", "codigo", "subida", "vacia"];
const materiasMixtas = ["mixto-movil", "mixto-pc", "abandono"];
const congeladas = ["movil", "pc"];
for (const materia of [...materias, ...materiasMixtas]) {
  mkdirSync(join(raiz, materia));
  for (const f of ["preguntas.json", "conceptos.json", "desarrollo.json", "pdfs"]) cpSync(join("prueba", f), join(raiz, materia, f), { recursive: true });
  const datos = materiasMixtas.includes(materia) ? mixtas : materia === "repaso" ? conFecha : base;
  writeFileSync(join(raiz, materia, "materia.json"), JSON.stringify({ ...datos, congelado: congeladas.includes(materia) }));
}
const servir = () => spawn("../target/debug/servidor", [estudiantes, "127.0.0.1:8691", "--estudiante", "gara"], { stdio: "ignore" });
let servidor = servir();

async function hasta(condicion: () => boolean | Promise<boolean>, ms = 5000) {
  const fin = Date.now() + ms;
  while (!(await condicion()) && Date.now() < fin) await new Promise((r) => setTimeout(r, 50));
}
const responde = () => fetch("http://127.0.0.1:8691/api/materias").then((r) => r.ok, () => false);
await hasta(responde);
const guardadoEn = (page: Page, ruta: string, texto: string) =>
  page.waitForResponse((r) => r.url().endsWith(ruta) && r.request().method() !== "GET" && (r.request().postData() ?? "").includes(texto));

const navegador = await chromium.launch();
const hoja = await (await navegador.newPage({ serviceWorkers: "block", viewport: { width: 600, height: 800 } })).screenshot();
mkdirSync("capturas", { recursive: true });

const pedidas = new Map<Page, Set<string>>();
async function abrir(materia: string, width: number, height: number) {
  const page = await navegador.newPage({ serviceWorkers: "block", viewport: { width, height } });
  pedidas.set(page, new Set());
  await page.route("**/paginas/**", (r) => {
    pedidas.get(page)!.add(r.request().url());
    return r.fulfill({ contentType: "image/png", body: hoja });
  });
  await page.goto(`http://127.0.0.1:8691/${materia}/`);
  await page.getByText(/^Tipo test \(/).click();
  return page;
}
const visible = (page: Page, sel: string) => page.locator(sel).first().isVisible();
async function editar(page: Page) {
  if (await page.getByTitle("Más").isVisible()) await page.getByTitle("Más").click();
  await page.getByTitle("Editar la pregunta").click();
}
const contestar = (page: Page) => page.locator(".opcion button").first().click();
const rejilla = (page: Page) => page.getByTitle("Las preguntas").filter({ visible: true });
async function irA(page: Page, n: number) {
  await rejilla(page).click();
  await page.locator(".cuadricula button", { hasText: new RegExp(`^${n}$`) }).click();
}

async function navegar(page: Page, nombre: string) {
  await page.reload();
  await rejilla(page).getByText("2 / 12").waitFor();
  await irA(page, 4);
  await rejilla(page).getByText("4 / 12").waitFor();
  assert.equal(await page.locator(".icono").count(), 0, "una pregunta saltada espera su respuesta");
  await rejilla(page).click();
  assert(await page.getByText("Terminar la sesión").isDisabled(), "terminar queda gris con preguntas sin contestar");
  await page.getByText("Te faltan 11 preguntas. Contéstalas para terminar.").waitFor();
  assert.equal(await page.locator(".cuadricula button.outline-2").count(), 1, "la cuadrícula marca la pregunta actual");
  await page.screenshot({ path: `capturas/${nombre}-cuadricula.png` });
  await page.locator(".cuadricula button", { hasText: /^1$/ }).click();
  assert(await page.locator(".opcion button").first().isDisabled(), "una pregunta contestada no cambia de respuesta");
  assert.equal(await page.locator(".icono").count(), 1, "una pregunta contestada antes de recargar solo marca la correcta");

  if (await page.getByTitle("Más").isVisible()) {
    await page.getByTitle("Más").click();
    await page.screenshot({ path: `capturas/${nombre}-menu.png` });
    await page.mouse.click(200, 400);
    assert(!(await page.getByTitle("Copiar la pregunta y las opciones").isVisible()), "un toque fuera cierra el menú");
  }
  if (nombre === "movil") {
    await page.locator(".donde").evaluate((e) => (e.textContent = "Propiedad intelectual · sin ver"));
    await page.screenshot({ path: "capturas/movil-arriba.png", clip: { x: 0, y: 0, width: 390, height: 80 } });
    assert(await page.locator(".donde").evaluate((e) => e.scrollWidth <= e.clientWidth), "el texto de arriba se lee entero");
  }
  await editar(page);
  assert.equal(await page.locator(".hoja").count(), 0, "la edición oculta la hoja");
  assert.equal(await page.locator(".nota").count(), 0, "la edición oculta la nota");
  await page.screenshot({ path: `capturas/${nombre}-editar.png` });
  await page.locator("textarea").first().fill("¿Un enunciado editado?");
  await page.getByPlaceholder("Su explicación").first().fill("Una explicación editada");
  await page.getByText("Guardar").click();
  await page.getByText("¿Un enunciado editado?").waitFor();
  const banco = await page.evaluate(() => fetch("api/inicio").then((r) => r.json()));
  type Opcion = { texto: string; explicacion: string };
  const editadas = banco.banco.filter((q: { pregunta: string }) => q.pregunta === "¿Un enunciado editado?");
  assert.equal(editadas.length, 1, "la edición llega al banco");
  const { correcta, distractores } = editadas[0] as { correcta: Opcion; distractores: Opcion[] };
  assert([correcta, ...distractores].some((o) => o.explicacion === "Una explicación editada"), "la explicación editada llega al banco");
  await editar(page);
  const laCorrecta = await page.locator("textarea.border-acierto").inputValue();
  await page.locator("textarea:not([placeholder]):not(.border-acierto)").nth(1).fill(laCorrecta);
  await page.getByText("Guardar").click();
  await page.getByText(/un distractor es la respuesta correcta/).waitFor();
  assert.equal(await page.locator("textarea:not([placeholder]):not(.border-acierto)").nth(1).inputValue(), laCorrecta, "un error deja el texto editado");
  await page.getByText("Cancelar").click();
  await editar(page);
  await page.locator("textarea").first().fill("Otro");
  await page.getByText("Cancelar").click();
  await page.getByText("¿Un enunciado editado?").waitFor();
  await editar(page);
  await page.locator("textarea").first().fill("Otro texto");
  await irA(page, 5);
  assert.equal(await page.getByText("Guardar").count(), 0, "una edición a medias se cierra al cambiar de pregunta");

  page.once("dialog", (d) => d.accept());
  await page.getByTitle("Abandonar").click();
  await page.getByText(/^Simulacro/).click();
  assert(!(await visible(page, ".pomodoro")), "en un simulacro solo se ve su reloj");
  const historial = join(raiz, nombre, "respuestas.jsonl");
  const lineas = () => (existsSync(historial) ? readFileSync(historial, "utf8").trim().split("\n").length : 0);
  const antes = lineas();
  for (let k = 0; k < 20; k++) {
    if (k === 0) {
      await page.locator(".opcion button").first().click();
      await page.locator(".opcion").last().locator("button").first().click();
      assert((await page.locator(".opcion").last().getAttribute("class"))!.includes("border-acento"), "la respuesta del simulacro cambia");
      assert(!(await page.locator(".opcion").first().getAttribute("class"))!.includes("border-acento"), "solo la última elegida queda marcada");
    } else await page.locator(".opcion button").first().click();
    assert.equal(await page.locator(".icono").count(), 0, "el simulacro no corrige al momento");
    if (k < 19) await page.getByRole("button", { name: /^Siguiente/ }).filter({ visible: true }).last().click();
  }
  await page.waitForTimeout(500);
  assert.equal(lineas(), antes, "el simulacro no manda respuestas al historial antes de terminar");
  await irA(page, 3);
  if (nombre === "movil") await page.getByRole("button", { name: "Terminar", exact: true }).filter({ visible: true }).click();
  else {
    await rejilla(page).click();
    await page.getByText("Terminar el simulacro").click();
  }
  await page.getByText("El simulacro ha terminado").waitFor();
  await hasta(() => lineas() - antes >= 20);
  assert.equal(lineas() - antes, 20, "cada pregunta del simulacro entra una vez en el historial, al terminar");
  await page.screenshot({ path: `capturas/${nombre}-final.png` });
  await page.locator(".cuadricula button", { hasText: /^5$/ }).click();
  await page.getByText(/^Revisión · /).waitFor();
  assert((await page.locator(".icono").count()) > 0, "la revisión corrige");
  await page.getByRole("button", { name: "Resultado", exact: true }).filter({ visible: true }).click();
  await page.getByText("El simulacro ha terminado").waitFor();
}

async function desarrollar(nombre: string, width: number, height: number) {
  const materia = `desarrollo-${nombre}`;
  const page = await navegador.newPage({ serviceWorkers: "block", viewport: { width, height } });
  await page.route("**/paginas/**", (r) => r.fulfill({ contentType: "image/png", body: hoja }));
  await page.goto(`http://127.0.0.1:8691/${materia}/`);
  const boton = page.locator("button.desarrollo");
  await boton.getByText("Desarrollo (2)").waitFor();
  const sesion = (await page.getByText(/^Tipo test \(/).boundingBox())!;
  assert((await boton.boundingBox())!.x > sesion.x, "el botón de desarrollo va a la derecha de la sesión");
  await page.screenshot({ path: `capturas/${nombre}-inicio-desarrollo.png`, fullPage: true });
  await boton.click();
  await page.getByText(/^1 \/ 2 · RGPD · sin ver$/).waitFor();
  await page.screenshot({ path: `capturas/${nombre}-desarrollo.png` });
  const borrador = guardadoEn(page, "/api/ronda", "Mi respuesta");
  await page.locator(".respuesta").fill("Mi respuesta");
  await borrador;
  await page.reload();
  assert.equal(await page.locator(".respuesta").inputValue(), "Mi respuesta", "el texto vuelve al recargar");
  await page.getByText("Ver respuesta modelo").click();
  assert.equal(await page.locator(".puntos li").count(), 4, "la solución lleva los 4 puntos");
  const texto = (await page.locator(".respuesta").boundingBox())!;
  const modelo = (await page.locator(".modelo").boundingBox())!;
  if (width >= 900) assert(modelo.x > texto.x + texto.width - 1, "en el PC, el modelo va al lado del texto");
  else assert(modelo.y > texto.y + texto.height - 1, "en el móvil, el modelo va debajo del texto");
  await page.screenshot({ path: `capturas/${nombre}-desarrollo-solucion.png`, fullPage: true });
  await page.locator(".puntos .ver-pagina").first().click();
  await page.locator(".pagina img").waitFor();
  await page.goBack();
  assert.equal(await page.locator(".pagina").count(), 0, "el botón de atrás cierra la página");
  await page.getByText("La sabía", { exact: true }).click();
  await page.getByText(/^2 \/ 2 · /).waitFor();
  assert.equal(await page.locator(".respuesta").inputValue(), "", "la pregunta siguiente empieza en blanco");
  assert.equal(await page.locator(".corregir-luego").count(), 0, "«Corregir luego» sale con la respuesta modelo");
  await page.locator(".desarrollo").getByTitle("Anterior").click();
  await page.locator(".hecha").getByText("La sabía").waitFor();
  assert.match(await page.locator(".metadatos").innerText(), / · vuelve en \d+ (horas?|días?)$/, "la pregunta hecha dice cuándo vuelve");
  assert(await page.locator(".respuesta").evaluate((e: HTMLTextAreaElement) => e.readOnly), "una pregunta hecha no se edita");
  await page.locator(".desarrollo").getByTitle("Siguiente").click();
  await page.getByText(/^2 \/ 2 · /).waitFor();
  await page.getByText("Ver respuesta modelo").click();
  assert(await page.locator(".corregir-luego").isDisabled(), "un cuadro vacío no se deja sin corregir");
  await page.locator(".respuesta").fill("Otra respuesta");
  await page.screenshot({ path: `capturas/${nombre}-desarrollo-notas.png`, fullPage: true });
  await page.locator(".corregir-luego").click();
  await page.getByText(/^Tipo test \(/).waitFor();
  await page.getByText("1 respuesta sin corregir").waitFor();
  assert(await page.getByText(/^Tipo test \(/).isEnabled(), "el aviso de respuestas sin corregir no bloquea empezar");
  await page.screenshot({ path: `capturas/${nombre}-sin-corregir.png`, fullPage: true });
  await hasta(() => lineasDe(materia, "desarrollo.jsonl").length >= 3);
  const lineas = readFileSync(join(raiz, materia, "desarrollo.jsonl"), "utf8").trim().split("\n");
  assert.equal(lineas.length, 3, "las 2 respuestas y la corrección de la primera llegan a desarrollo.jsonl");
  assert.equal(lineasDe(materia, "desarrollo.jsonl").filter((l) => "nota" in l).length, 1, "«Corregir luego» guarda la respuesta sin corrección");
  assert(!existsSync(join(raiz, materia, "respuestas.jsonl")), "una nota de desarrollo no toca el historial de test");
  await page.close();
}

async function mixto(materia: string, width: number, height: number) {
  const page = await navegador.newPage({ serviceWorkers: "block", viewport: { width, height } });
  await page.goto(`http://127.0.0.1:8691/${materia}/`);
  await page.getByText("Simulacro (2 de desarrollo y 20 de test)").click();
  await page.locator(".desarrollo-del-simulacro").getByText(/ · desarrollo$/).waitFor();
  assert.equal(await page.locator(".modelo, .puntos").count(), 0, "el desarrollo del simulacro solo enseña el enunciado y el cuadro");
  const borrador = guardadoEn(page, "/api/ronda", "Mi desarrollo");
  await page.locator(".respuesta").fill("Mi desarrollo");
  await page.screenshot({ path: `capturas/${materia}-desarrollo.png` });
  await borrador;
  await page.reload();
  assert.equal(await page.locator(".respuesta").inputValue(), "Mi desarrollo", "el texto del simulacro vuelve al recargar");
  await page.getByRole("button", { name: "Siguiente ›" }).click();
  await page.getByTitle("Las preguntas").getByText("2 / 22").waitFor();
  await page.getByRole("button", { name: "Siguiente ›" }).click();
  await rejilla(page).getByText("3 / 22").waitFor();
  for (let k = 0; k < 20; k++) {
    await page.locator(".opcion button").first().click();
    if (k < 19) await page.getByRole("button", { name: /^Siguiente/ }).filter({ visible: true }).last().click();
  }
  await rejilla(page).click();
  await page.getByText("Terminar el simulacro").click();
  await page.getByText("El simulacro ha terminado").waitFor();
  assert.equal(await page.locator(".correccion").count(), 2, "cada desarrollo sale en el final");
  await page.locator(".nota-del-simulacro").getByText("desarrollo sin corregir").waitFor();
  assert.equal(await page.locator(".cuadricula button").count(), 20, "la cuadrícula del final es del test");
  assert.equal(await page.locator(".cuadricula button.outline-2").count(), 0, "el final no marca ninguna pregunta como actual");
  await page.screenshot({ path: `capturas/${materia}-final.png`, fullPage: true });
  await page.locator(".correccion").nth(1).getByText("No la sabía").waitFor();
  await hasta(() => lineasDe(materia, "desarrollo.jsonl").length >= 2);
  assert.deepEqual(lineasDe(materia, "desarrollo.jsonl").map((l) => "nota" in l), [false, true], "sin un clic, la respuesta con texto queda sin corregir");
  await page.locator(".correccion").first().getByRole("button", { name: "La sabía", exact: true }).click();
  await page.locator(".nota-del-simulacro").getByText(/Nota: .+ sobre 10/).waitFor();
  await hasta(() => lineasDe(materia, "desarrollo.jsonl").length >= 3);
  const lineas = readFileSync(join(raiz, materia, "desarrollo.jsonl"), "utf8").trim().split("\n");
  assert.equal(lineas.length, 3, "la respuesta con texto, el Again del vacío y la corrección llegan a desarrollo.jsonl");
  await page.close();
}

const siguiente = (page: Page) => page.getByRole("button", { name: /^Siguiente/ }).filter({ visible: true }).last().click();
const lineasDe = (materia: string, archivo: string) => {
  const ruta = join(raiz, materia, archivo);
  return existsSync(ruta) ? readFileSync(ruta, "utf8").split("\n").slice(0, -1).map((l) => JSON.parse(l)) : [];
};
const guardado = (page: Page, clave: string) => page.evaluate((k) => JSON.parse(localStorage.getItem(k) ?? "null"), clave);

async function sinRed() {
  const aviso = "Sin red: la respuesta se envía al volver la red.";
  const page = await abrir("red", 1280, 800);
  await page.route("**/api/respuestas", (r) => r.abort());
  await contestar(page);
  await page.getByText(aviso).waitFor();
  assert.equal((await guardado(page, "red-pendientes")).length, 1, "una respuesta sin red espera en localStorage");
  assert.equal(lineasDe("red", "respuestas.jsonl").length, 0, "una respuesta sin red no llega al historial");
  const nota = guardadoEn(page, "/api/notas", "Una nota");
  await page.locator(".nota").fill("Una nota");
  await nota;
  assert(await page.getByText(aviso).isVisible(), "una nota enviada bien no borra el aviso de la respuesta sin red");
  await page.unroute("**/api/respuestas");
  await page.route("**/api/respuestas", async (r) => {
    await new Promise((x) => setTimeout(x, 300));
    await r.continue();
  });
  for (let k = 0; k < 2; k++) {
    await siguiente(page);
    await contestar(page);
  }
  await hasta(async () => lineasDe("red", "respuestas.jsonl").length >= 3 && (await guardado(page, "red-pendientes")).length === 0 && (await page.getByText(aviso).count()) === 0);
  const historial = lineasDe("red", "respuestas.jsonl");
  assert.equal(historial.length, 3, "al volver la red llegan las 3 respuestas");
  assert.equal(new Set(historial.map((l) => l.id)).size, 3, "las respuestas en cola no se repiten");
  assert.deepEqual(historial.map((l) => l.ts), historial.map((l) => l.ts).sort(), "las respuestas llegan en el orden en que se contestaron");
  assert.equal((await guardado(page, "red-pendientes")).length, 0, "las respuestas enviadas salen de la lista de pendientes");
  assert.equal(await page.getByText(aviso).count(), 0, "con todas enviadas, el aviso desaparece");
  await page.close();

  const dev = await navegador.newPage({ serviceWorkers: "block", viewport: { width: 1280, height: 800 } });
  await dev.route("**/api/desarrollo", (r) => r.abort());
  await dev.goto("http://127.0.0.1:8691/red-desarrollo/");
  await dev.locator("button.desarrollo").click();
  await dev.locator(".respuesta").fill("Mi respuesta");
  await dev.getByText("Ver respuesta modelo").click();
  await dev.getByText("La sabía", { exact: true }).click();
  await hasta(async () => ((await guardado(dev, "red-desarrollo-pendientes-desarrollo")) ?? []).length > 0);
  assert((await guardado(dev, "red-desarrollo-pendientes-desarrollo")).length > 0, "una nota de desarrollo sin red espera en su lista");
  assert.equal(await guardado(dev, "red-desarrollo-pendientes"), null, "el desarrollo no usa la lista del test");
  await dev.close();
}

async function rondaGuardada() {
  const url = "http://127.0.0.1:8691/ronda/";
  const a = await abrir("ronda", 390, 844);
  await rejilla(a).getByText("1 / 12").waitFor();
  await hasta(() => existsSync(join(raiz, "ronda", "ronda.json")));
  const ronda = await guardado(a, "ronda-ronda");
  const b = await navegador.newPage({ serviceWorkers: "block", viewport: { width: 390, height: 844 } });
  await b.goto(url);
  await rejilla(b).getByText("1 / 12").waitFor();
  assert.deepEqual((await guardado(b, "ronda-ronda")).ronda.ids, ronda.ronda.ids, "la ronda más nueva del servidor vuelve al cargar y queda en localStorage");
  await a.close();
  await b.close();

  const d = await navegador.newPage({ serviceWorkers: "block", viewport: { width: 390, height: 844 } });
  let liberar!: () => void;
  const espera = new Promise<void>((r) => (liberar = r));
  await d.route("**/api/ronda", async (r) => {
    if (r.request().method() === "GET") await espera;
    await r.continue();
  });
  await d.goto(url);
  const simulacroEnElServidor = d.waitForResponse(
    (r) => r.url().endsWith("/api/ronda") && r.request().method() === "PUT" && JSON.parse(r.request().postData() ?? "{}").ronda?.simulacro === true,
  );
  await d.getByText(/^Simulacro/).click();
  await rejilla(d).getByText("1 / 20").waitFor();
  liberar();
  await d.waitForTimeout(500);
  await rejilla(d).getByText("1 / 20").waitFor();
  await simulacroEnElServidor;
  await d.close();

  const c = await navegador.newPage({ serviceWorkers: "block", viewport: { width: 390, height: 844 } });
  await c.goto(url);
  await rejilla(c).getByText("1 / 20").waitFor();
  await c.evaluate(() => {
    const g = JSON.parse(localStorage.getItem("ronda-ronda")!);
    g.ronda.limite = Date.now() - 5000;
    g.guardada = new Date(Date.now() + 60000).toISOString();
    localStorage.setItem("ronda-ronda", JSON.stringify(g));
  });
  await c.reload();
  await c.getByText("El simulacro ha terminado").waitFor();
  const lineas = lineasDe("ronda", "respuestas.jsonl").length;
  await c.waitForTimeout(2500);
  await c.getByText("El simulacro ha terminado").waitFor();
  assert.equal(lineasDe("ronda", "respuestas.jsonl").length, lineas, "un simulacro con el límite pasado termina una sola vez");
  await c.close();
}

async function sinSaber() {
  const page = await abrir("blanco", 390, 844);
  await page.getByRole("button", { name: "No la sé" }).filter({ visible: true }).click();
  assert.equal(await page.locator(".icono").count(), 1, "«No la sé» no elige opción: solo se marca la correcta");
  await hasta(() => lineasDe("blanco", "respuestas.jsonl").length >= 1);
  assert.equal(lineasDe("blanco", "respuestas.jsonl").length, 1, "«No la sé» entra en el historial");
  page.once("dialog", (d) => d.accept());
  await page.getByTitle("Abandonar").click();
  await page.getByText(/^Simulacro/).click();
  await page.getByRole("button", { name: "En blanco" }).filter({ visible: true }).click();
  assert.equal(await page.locator(".opcion.border-acento").count(), 0, "«En blanco» no elige opción");
  await page.close();
}

async function conRepaso() {
  const page = await abrir("repaso", 390, 844);
  const enunciado = () => page.locator("p.font-semibold").first().innerText();
  const quedan = (n: number) => rejilla(page).getByText(`Quedan ${n}`, { exact: true }).waitFor();
  const correctas = new Map<string, string>();
  const { banco } = await page.evaluate(() => fetch("api/inicio").then((r) => r.json()));
  for (const q of banco as { pregunta: string; correcta: { texto: string } }[]) correctas.set(q.pregunta, q.correcta.texto);
  const responder = async (acierta: boolean) => {
    const texto = correctas.get(await enunciado())!;
    const opciones = page.locator(".opcion");
    const textos = await opciones.evaluateAll((os) => os.map((o) => o.querySelector("button")!.innerText));
    const buena = textos.findIndex((t) => t.includes(texto));
    await opciones.nth(acierta ? buena : (buena + 1) % textos.length).locator("button").first().click();
  };
  const siguiente = () => page.getByRole("button", { name: /^(Siguiente|Terminar)$/ }).filter({ visible: true }).click();

  for (let k = 0; k < 5; k++) {
    await responder(false);
    await siguiente();
  }
  page.once("dialog", (d) => d.accept());
  await page.getByTitle("Abandonar").click();
  await page.getByText("Repasar falladas (5)").waitFor();
  await page.screenshot({ path: "capturas/movil-inicio-repaso.png" });
  await page.locator(".volver").click();
  await page.locator(".materia[href='/repaso/']").getByText("5 vencidas Faltan 10 días para el examen").waitFor();
  await page.screenshot({ path: "capturas/movil-materias.png" });
  await page.locator(".materia[href='/repaso/']").click();
  await page.getByText("Repasar falladas (5)").click();
  await quedan(5);
  const primera = await enunciado();
  await responder(false);
  await page.getByText(/ · vuelve en este repaso$/).waitFor();
  await quedan(5);
  await page.screenshot({ path: "capturas/movil-repaso.png" });
  await siguiente();
  for (let k = 0; k < 3; k++) {
    assert.notEqual(await enunciado(), primera, "la fallada no vuelve antes de otras 3");
    await responder(true);
    await siguiente();
  }
  assert.equal(await enunciado(), primera, "la fallada vuelve tras otras 3");
  await page.reload();
  await quedan(5);
  assert.equal(await enunciado(), primera, "el repaso sigue tras recargar");
  let respuestas = 4;
  for (; !(await page.getByText("El repaso ha terminado").isVisible()); respuestas++) {
    assert(respuestas < 20, "el repaso acaba");
    await page.waitForTimeout(350);
    await responder(true);
    await siguiente();
  }
  assert.equal(respuestas, 10, "cada pregunta sale con 2 aciertos, y la última de la cola con 1");
  assert.match(
    await page.locator(".ganado").innerText(),
    /^Sabes \d+ preguntas \(\+\d+\)\nSacar más de 5: (del \d+ % al )?\d+ %$/,
    "el final dice lo que ganas con la ronda",
  );
  await page.screenshot({ path: "capturas/movil-repaso-final.png" });
  await hasta(() => lineasDe("repaso", "respuestas.jsonl").length >= 5 + respuestas);
  await page.getByText("Volver al inicio").click();
  await page.getByText(/^Simulacro/).waitFor();
  assert.equal(await page.getByText(/^Repasar falladas/).count(), 0, "sin falladas no hay botón de repaso");
  await page.getByText("Faltan 10 días para el examen").waitFor();
  assert.match(await page.locator(".hitos").innerText(), /\+3 sesiones/, "el inicio dice la probabilidad en unas sesiones más");
  await page.screenshot({ path: "capturas/movil-hitos.png", fullPage: true });
  assert.equal(await page.locator(".del-dia").innerText(), "Hoy: 15 respuestas, 9 aciertos", "el progreso cuenta las respuestas de hoy");
  assert.deepEqual(
    (await page.locator(".flojo > span").allInnerTexts()).map((t) => t.split(" últimas")[0]),
    ["2 de 4", "1 de 2"],
    "los conceptos flojos salen con sus aciertos",
  );
  await page.locator(".progreso").screenshot({ path: "capturas/movil-progreso.png" });
  await page.getByText(/^Simulacro/).click();
  for (let k = 0; k < 20; k++) {
    if (k < 2) await responder(false);
    else if (k === 2) await page.getByRole("button", { name: "En blanco" }).click();
    else await responder(true);
    if (k < 19) await siguiente();
  }
  await page.getByRole("button", { name: "Terminar", exact: true }).filter({ visible: true }).click();
  await page.getByText("Repasar las 3 falladas").click();
  await quedan(3);
  await page.close();
}

async function conCodigo() {
  const programa = "fn main() {\n    let s = String::from(\"hola\");\n    println!(\"{s}, un texto largo que no cabe en el móvil\");\n}";
  const ruta = join(raiz, "codigo", "preguntas.json");
  const conPrograma = JSON.parse(readFileSync(ruta, "utf8")).map((q: { correcta: object }) => ({
    ...q,
    pregunta: `¿Qué imprime este programa?\n\`\`\`rust\n${programa}\n\`\`\``,
    correcta: { ...q.correcta, texto: "```\nhola\n  mundo\n```" },
  }));
  writeFileSync(ruta, JSON.stringify(conPrograma));
  const page = await abrir("codigo", 390, 844);
  assert.equal(await page.locator("p > .codigo").textContent(), programa, "el bloque conserva las líneas y la sangría, sin el lenguaje");
  await page.locator(".opcion .codigo").click();
  assert.equal(await page.locator(".icono").count(), 1, "un clic en el código de una opción contesta");
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "una línea larga no ensancha la página");
  await page.screenshot({ path: "capturas/movil-codigo.png" });
  await page.close();
}

async function conSubida() {
  const page = await navegador.newPage({ serviceWorkers: "block", viewport: { width: 390, height: 844 } });
  await page.goto("http://127.0.0.1:8691/subida/");
  const repetido = readFileSync(join("prueba", "pdfs", "1_Legislacion.pdf"));
  const bueno = Buffer.concat([repetido, Buffer.from("\n")]);
  const grande = Buffer.concat([bueno, Buffer.alloc(21 * 2 ** 20, "\n")]);
  await page.locator(".pdfs input").setInputFiles([
    { name: "Apuntes nuevos.PDF", mimeType: "application/pdf", buffer: bueno },
    { name: "falso.pdf", mimeType: "application/pdf", buffer: Buffer.from("hola") },
    { name: "a trozos.pdf", mimeType: "application/pdf", buffer: grande },
    { name: "otra vez.pdf", mimeType: "application/pdf", buffer: repetido },
  ]);
  await page.getByText("falso.pdf: No es un PDF, o pide una contraseña").waitFor();
  await page.getByText("otra vez.pdf: La materia ya tiene este PDF, con el nombre 1_Legislacion.pdf").waitFor();
  await page.locator(".suelto", { hasText: "Apuntes nuevos.pdf" }).getByText("Pide a Claude que lo añada al temario").waitFor();
  await page.locator(".suelto", { hasText: "a trozos.pdf" }).getByText("Pide a Claude que lo añada al temario").waitFor();
  assert.equal(readFileSync(join(raiz, "subida", "pdfs", "a trozos.pdf")).length, grande.length, "un PDF de 2 trozos llega entero");
  await page.locator(".pdfs").scrollIntoViewIfNeeded();
  await page.screenshot({ path: "capturas/movil-subida.png" });
  await page.close();
}

async function conBancoVacio() {
  for (const f of ["preguntas.json", "desarrollo.json"]) writeFileSync(join(raiz, "vacia", f), "[]");
  const page = await navegador.newPage({ serviceWorkers: "block", viewport: { width: 390, height: 844 } });
  await page.goto("http://127.0.0.1:8691/vacia/");
  await page.getByText("El banco no tiene preguntas").waitFor();
  const enlaces = await page.locator(".pdf-del-temario a").evaluateAll((as) => as.map((a) => a.getAttribute("href")));
  assert.deepEqual(enlaces, Object.keys(base.pdfs).map((pdf) => `pdfs/${pdf}`), "un banco vacío enseña los PDFs del temario");
  await page.screenshot({ path: "capturas/movil-vacia.png" });
  await page.close();
}

async function conTeclas() {
  const page = await abrir("teclas", 1280, 800);
  const opciones = page.locator(".opcion");
  const elegida = () => page.locator(".icono").count();
  await page.keyboard.press("Space");
  await rejilla(page).getByText("1 / 12").waitFor();
  assert.equal(await elegida(), 0, "el espacio no salta una pregunta sin contestar");
  await page.keyboard.press("5");
  await page.keyboard.press("Control+c");
  assert.equal(await elegida(), 0, "una tecla sin opción o con Control no contesta");
  await page.locator(".nota").fill("1 z");
  assert.equal(await elegida(), 0, "escribir una nota no contesta");
  await page.locator(".nota").blur();
  await page.keyboard.press("x");
  await page.locator(".icono").first().waitFor();
  assert.match((await opciones.nth(1).getAttribute("class"))!, /border-(acierto|fallo) /, "la X elige la segunda opción");
  await page.getByTitle("Mostrar u ocultar la nota").focus();
  await page.keyboard.press("Space");
  await rejilla(page).getByText("2 / 12").waitFor();
  await page.getByTitle("Tapar las opciones").click();
  assert.equal(await opciones.count(), 0, "las opciones salen tapadas");
  assert(await page.getByRole("button", { name: "No la sé" }).isVisible(), "«No la sé» sigue a la vista");
  await page.screenshot({ path: "capturas/pc-tapadas.png" });
  await page.keyboard.press("1");
  await opciones.first().waitFor();
  assert.equal(await elegida(), 0, "la primera tecla destapa, y no contesta");
  await page.keyboard.press("1");
  await page.locator(".icono").first().waitFor();
  await page.reload();
  await rejilla(page).getByText("3 / 12").waitFor();
  await page.getByRole("button", { name: "Ver las opciones" }).click();
  await opciones.first().waitFor();
  page.once("dialog", (d) => d.accept());
  await page.getByTitle("Abandonar").click();
  await page.getByText(/^Simulacro/).click();
  await opciones.first().waitFor();
  for (let k = 0; k < 20; k++) {
    await page.keyboard.press("1");
    if (k < 19) await page.keyboard.press("Space");
  }
  await rejilla(page).getByText("20 / 20").waitFor();
  await page.keyboard.press("Space");
  await page.waitForTimeout(200);
  assert(!(await page.getByText("El simulacro ha terminado").isVisible()), "el espacio no termina el simulacro");
  await page.close();
}

async function sinExamen() {
  const page = await navegador.newPage({ serviceWorkers: "block", viewport: { width: 390, height: 844 } });
  const url = "http://127.0.0.1:8691/sin-examen/";
  await page.goto(url);
  await page.getByText(/^Simulacro/).click();
  await page.getByRole("button", { name: "En blanco" }).filter({ visible: true }).click();
  await hasta(async () => (await guardado(page, "sin-examen-ronda")).ronda.respuestas.length === 1);
  const archivo = join(raiz, "sin-examen", "materia.json");
  writeFileSync(archivo, JSON.stringify({ ...JSON.parse(readFileSync(archivo, "utf8")), examen: { opciones: 4 } }));
  await page.reload();
  await page.getByText(/^Tipo test \(/).waitFor();
  await hasta(() => lineasDe("sin-examen", "respuestas.jsonl").length >= 1);
  assert.equal(lineasDe("sin-examen", "respuestas.jsonl").length, 1, "un simulacro a medias que no vuelve deja sus respuestas en el historial");
  assert.equal(await page.getByText(/^Simulacro/).count(), 0, "una materia sin examen no tiene simulacro");
  assert.equal(await page.locator("input[type=range]").count(), 0, "una materia sin examen no tiene nota que sacar");
  await page.screenshot({ path: "capturas/movil-sin-examen.png", fullPage: true });
  await page.getByText(/^Tipo test \(/).click();
  await rejilla(page).getByText("1 / 12").waitFor();
  for (let k = 0; k < 12; k++) {
    await contestar(page);
    if (k < 11) await siguiente(page);
  }
  await page.getByRole("button", { name: "Terminar", exact: true }).filter({ visible: true }).click();
  await page.getByText(/^Aciertos: \d+ de 12$/).waitFor();
  assert.match(await page.locator(".ganado").innerText(), /^Sabes \d+ preguntas( \(\+\d+\))?$/, "sin examen, el final dice solo las preguntas que sabes");
  await page.close();
}

async function abandonarMixto() {
  const page = await navegador.newPage({ serviceWorkers: "block", viewport: { width: 1280, height: 800 } });
  await page.goto("http://127.0.0.1:8691/abandono/");
  await page.getByText("Simulacro (2 de desarrollo y 20 de test)").click();
  const borrador = guardadoEn(page, "/api/ronda", "Mi desarrollo");
  await page.locator(".respuesta").fill("Mi desarrollo");
  await borrador;
  await page.getByRole("button", { name: "Siguiente ›" }).click();
  await page.getByRole("button", { name: "Siguiente ›" }).click();
  await rejilla(page).getByText("3 / 22").waitFor();
  await contestar(page);
  page.once("dialog", (d) => d.accept());
  await page.getByTitle("Abandonar").click();
  await page.getByText(/^Tipo test \(/).waitFor();
  await hasta(() => lineasDe("abandono", "respuestas.jsonl").length >= 1 && lineasDe("abandono", "desarrollo.jsonl").length >= 1);
  assert.equal(lineasDe("abandono", "respuestas.jsonl").length, 1, "al abandonar entra la respuesta contestada");
  assert.equal(lineasDe("abandono", "desarrollo.jsonl").length, 1, "al abandonar solo entra el desarrollo con texto");
  await page.close();
}

async function listar(nombre: string, width: number, height: number) {
  const lista = await navegador.newPage({ serviceWorkers: "block", viewport: { width, height } });
  await lista.goto("http://127.0.0.1:8691/");
  await lista.locator(".materia").first().waitFor();
  assert.equal(await lista.locator(".materia").count(), materias.length + materiasMixtas.length - congeladas.length, "la lista lleva cada materia sin congelar de la raíz");
  await lista.screenshot({ path: `capturas/${nombre}-lista.png` });
  await lista.locator(`.materia[href="/lista-${nombre}/"]`).click();
  await lista.getByText(/^Tipo test \(/).waitFor();

  const temas = lista.locator(".tema input");
  assert.equal(await temas.count(), 5, "una casilla por tema");
  await temas.nth(1).uncheck();
  await lista.getByText(/^Solo se muestran 4 de 5 temas\. Puedes cambiar la selección abajo\.$/).waitFor();
  await lista.reload();
  await lista.getByText(/^Solo se muestran 4 de 5 temas\. Puedes cambiar la selección abajo\.$/).waitFor();
  assert(!(await temas.nth(1).isChecked()), "la selección vuelve al recargar");
  await lista.getByText(/^0 sabes \(de \d+\)$/).waitFor();
  assert.equal(await lista.locator(".tema").getByText(/ · 0\/\d+ desarrollo$/).count() > 0, true, "un tema cuenta sus desarrollos");
  assert.equal(await lista.locator(".apartado").count(), 0, "los apartados empiezan plegados");
  await lista.locator(".abrir-tema").first().click();
  await lista.locator(".apartado input").first().uncheck();
  assert(await lista.evaluate(() => (document.querySelector(".tema input") as HTMLInputElement).indeterminate), "un tema a medias");
  await lista.screenshot({ path: `capturas/${nombre}-seleccion.png`, fullPage: true });
  await temas.nth(0).click();
  assert(await lista.locator(".apartado input").first().isChecked(), "un clic en un tema a medias marca sus apartados");
  for (let k = 0; k < 5; k++) await temas.nth(k).setChecked(false);
  assert(await lista.getByText(/^Tipo test \(/).isDisabled(), "sin nada marcado, la sesión no empieza");
  assert(await lista.getByText(/^Simulacro/).isDisabled(), "sin nada marcado, el simulacro no empieza");
  for (let k = 0; k < 5; k++) await temas.nth(k).setChecked(true);
  assert.equal(await lista.getByText(/ temas$/).count(), 0, "con todo marcado, la tarjeta no nombra los temas");
  await lista.locator(".plegar-temas").click();
  assert.equal(await temas.count(), 0, "la tarjeta plegada esconde los temas");
  await lista.getByText("5 de 5 marcados").waitFor();
  await lista.reload();
  await lista.getByText("5 de 5 marcados").waitFor();
  assert.equal(await temas.count(), 0, "la tarjeta sigue plegada tras recargar");
  await lista.screenshot({ path: `capturas/${nombre}-temas-plegados.png` });
  await lista.locator(".plegar-temas").click();
  await lista.locator(".volver").click();
  await lista.locator(".materia").first().waitFor();
  assert.equal(new URL(lista.url()).pathname, "/", "el enlace del inicio vuelve a la lista");
  await lista.route("**/api/materias", (r) => r.fulfill({ json: [] }));
  await lista.reload();
  await lista.getByText("No hay materias").waitFor();
  await lista.close();
}

async function pomodoro() {
  const contexto = await navegador.newContext({ serviceWorkers: "block", viewport: { width: 1280, height: 800 }, permissions: ["notifications"] });
  await contexto.addInitScript(() => {
    const avisos: string[] = [];
    const sonidos: number[] = [];
    Object.assign(window, { avisos, sonidos });
    window.Notification = class { static permission = "granted"; constructor(t: string, o: { body: string }) { avisos.push(`${t} · ${o.body}`); } } as unknown as typeof Notification;
    const empezar = OscillatorNode.prototype.start;
    OscillatorNode.prototype.start = function (t) { sonidos.push(1); return empezar.call(this, t); };
  });
  const url = "http://127.0.0.1:8691/";
  const reloj = await contexto.newPage();
  await reloj.goto(url);
  const titulo = await reloj.title();
  const pomodoro = reloj.locator(".pomodoro");
  const cambiar = (cambio: object) =>
    reloj.evaluate((c) => localStorage.setItem("pomodoro", JSON.stringify({ ...JSON.parse(localStorage.getItem("pomodoro")!), ...c })), cambio);
  const avisos = (page: Page) => page.evaluate(() => (window as unknown as { avisos: string[] }).avisos);
  const sonidos = (page: Page) => page.evaluate(() => (window as unknown as { sonidos: number[] }).sonidos.length);
  await pomodoro.getByText("25:00").waitFor();
  const mas = reloj.getByTitle("+5 min");
  const flecha = reloj.getByTitle("Los controles");
  await flecha.hover();
  assert(!(await mas.isVisible()), "el panel se abre con un clic, y no con el ratón encima");
  await flecha.click();
  await mas.waitFor();
  await reloj.screenshot({ path: "capturas/pc-pomodoro.png" });
  await reloj.keyboard.press("Escape");
  assert(!(await mas.isVisible()), "Escape cierra el panel");
  await flecha.click();
  await reloj.mouse.click(5, 700);
  assert(!(await mas.isVisible()), "un clic fuera cierra el panel");
  await flecha.click();
  await mas.click();
  await pomodoro.getByText("30:00").waitFor();
  await reloj.getByTitle("Reiniciar la fase").click();
  await pomodoro.getByText("25:00").waitFor();
  await reloj.getByTitle("Saltar el estudio").click();
  await pomodoro.getByText("5:00").waitFor();
  await reloj.getByTitle("Saltar la pausa").click();
  await reloj.getByTitle("Saltar el estudio").click();
  await reloj.getByTitle("Saltar la pausa").click();
  await reloj.getByTitle("Saltar el estudio").click();
  await pomodoro.getByText("20:00").waitFor();
  await pomodoro.getByTitle("Empezar").first().click();
  await hasta(async () => (await reloj.title()).endsWith(" · Pausa larga"));
  assert((await reloj.title()).startsWith("19:5") || (await reloj.title()).startsWith("20:00"), "la pestaña muestra el tiempo");
  await pomodoro.getByTitle("Pausar").first().click();
  await hasta(async () => (await reloj.title()) === titulo);
  assert.equal(await reloj.title(), titulo, "al parar vuelve el título de la página");
  await pomodoro.getByTitle("Seguir").first().click();
  await reloj.reload();
  await pomodoro.getByText(/^\s*19:5\d\s*$/).waitFor();

  const muda = await contexto.newPage();
  await muda.goto(url);
  await reloj.mouse.click(5, 700);
  await cambiar({ fase: "estudio", hechos: 0, fin: Date.now() + 1500 });
  await reloj.reload();
  await reloj.mouse.click(5, 700);
  await pomodoro.getByText("5:00").waitFor();
  await muda.locator(".pomodoro").getByText("5:00").waitFor();
  await new Promise((r) => setTimeout(r, 2500));
  assert.equal((await guardado(reloj, "pomodoro")).hechos, 1, "dos pestañas saltan la fase una sola vez");
  assert.deepEqual([await sonidos(reloj), await sonidos(muda)], [3, 0], "suena la pestaña con un clic, también tras una recarga");
  assert.deepEqual([await avisos(reloj), await avisos(muda)], [["Fin: Estudio · Sigue: Pausa"], []], "una sola pestaña avisa");
  await muda.close();

  await cambiar({ fase: "estudio", hechos: 2, dia: "ayer" });
  await reloj.reload();
  await pomodoro.getByText("Estudio · 1 de 3").waitFor({ state: "attached" });
  await flecha.click();
  await reloj.getByTitle("Saltar el estudio").click();
  await pomodoro.getByText("5:00").waitFor();
  await reloj.getByTitle("Volver al estudio 1").click();
  await pomodoro.getByText("25:00").waitFor();
  await pomodoro.getByText("Estudio · 1 de 3").waitFor({ state: "attached" });
  await contexto.close();
}

async function enElMovil() {
  const movil = await abrir("movil", 390, 844);
  await movil.screenshot({ path: "capturas/movil-pregunta.png" });
  assert(!(await visible(movil, ".tirador")), "el móvil no tiene tiradores");
  assert(!(await visible(movil, ".nota")), "el móvil oculta la nota sin la clave");
  const anchoMovil = (await movil.locator(".opcion button").first().boundingBox())!.width;
  await contestar(movil);
  assert.equal((await movil.locator(".opcion button").first().boundingBox())!.width, anchoMovil, "contestar no cambia las líneas de la opción");
  await movil.locator(".opcion .explicacion").first().waitFor();
  assert(!(await visible(movil, ".hoja img")), "el móvil no muestra la página en la hoja");
  assert(await visible(movil, ".chip"), "el móvil pliega las otras opciones");
  const marcadas = await movil.locator(".opcion:has(.icono)").count();
  const quedan = (n: number) => movil.waitForFunction((n) => document.querySelectorAll(".opcion").length === n, n);
  await quedan(marcadas);
  await movil.locator(".chip").click();
  await movil.waitForFunction((n) => document.querySelectorAll(".opcion").length > n, marcadas);
  assert.equal(await movil.locator(".opcion:has(.explicacion)").count(), await movil.locator(".opcion").count(), "«ver las otras» las abre con su explicación");
  await movil.locator(".chip").click();
  await quedan(marcadas);
  await movil.screenshot({ path: "capturas/movil-solucion.png" });
  await movil.locator(".ver-pagina").click();
  assert(await visible(movil, ".pagina img"), "la página se abre a pantalla completa");
  await movil.screenshot({ path: "capturas/movil-pagina.png" });
  await movil.goBack();
  assert.equal(await movil.locator(".pagina").count(), 0, "el botón de atrás cierra la página");
  await movil.locator(".ver-pagina").click();
  await movil.getByTitle("Cerrar").click();
  assert.equal(await movil.locator(".pagina").count(), 0, "la ✕ cierra la página");
  assert.equal(await movil.evaluate(() => history.state?.pagina === true), false, "la ✕ saca la página del historial");
  await navegar(movil, "movil");
}

async function enElPc() {
  const pc = await abrir("pc", 1280, 800);
  await hasta(() => pedidas.get(pc)!.size > 1);
  assert(pedidas.get(pc)!.size > 1, "la sesión pide las páginas de sus preguntas antes de la primera respuesta");
  assert(await visible(pc, ".vacia"), "el PC muestra la hoja vacía antes de contestar");
  assert.equal(await pc.locator(".tirador:visible").count(), 3);
  assert.equal(await pc.locator("[title*=tamaño]").count(), 0, "el PC no tiene el botón del engranaje");
  await pc.screenshot({ path: "capturas/pc-pregunta.png" });
  const anchoPc = (await pc.locator(".opcion button").first().boundingBox())!.width;
  await contestar(pc);
  await pc.locator(".hoja img.opacity-100").waitFor({ timeout: 5000 });
  assert.equal((await pc.locator(".opcion button").first().boundingBox())!.width, anchoPc, "contestar no cambia las líneas de la opción");
  assert(!(await visible(pc, ".ver-pagina")), "el PC no tiene el botón de la página");
  assert(!(await visible(pc, ".chip")), "el PC no pliega las opciones");
  const conExplicacion = () => pc.locator(".opcion:has(.explicacion)").count();
  assert.equal(await conExplicacion(), await pc.locator(".opcion:has(.icono)").count(), "solo la elegida y la correcta abren su explicación");
  const ojos = await pc.locator(".ver-explicacion").count();
  assert(ojos > 0, "las otras opciones llevan el ojo");
  const sinOjo = await conExplicacion();
  await pc.locator(".ver-explicacion").first().click();
  assert.equal(await conExplicacion(), sinOjo + 1, "el ojo abre la explicación de su opción");
  await pc.locator(".ver-explicacion").first().click();
  await pc.waitForFunction((n) => document.querySelectorAll(".opcion .explicacion").length === n, sinOjo);

  const asa = () => pc.locator(".tirador").nth(1).evaluate((t) => getComputedStyle(t, "::before").display);
  assert.equal(await asa(), "none", "el asa no se ve sin el ratón encima");
  const caja = (await pc.locator(".tirador").nth(1).boundingBox())!;
  await pc.mouse.move(caja.x + 12, 400);
  assert.equal(await asa(), "block", "el asa sale al pasar el ratón");
  const antes = (await pc.locator(".hoja").boundingBox())!.x;
  await pc.mouse.down();
  await pc.mouse.move(0.35 * 1280, 400, { steps: 5 });
  await pc.mouse.up();
  assert((await pc.locator(".hoja").boundingBox())!.x < antes - 100, "el separador mueve la hoja");
  const guardadas = JSON.parse(await pc.evaluate(() => localStorage.getItem("pc-columnas")!));
  assert(Math.abs(guardadas.s - 0.35) < 0.01, "las columnas quedan en localStorage");
  await pc.screenshot({ path: "capturas/pc-solucion.png" });

  const nota = guardadoEn(pc, "/api/notas", "Mi nota");
  await pc.locator(".nota").fill("Mi nota");
  await nota;
  const notas = await pc.evaluate(() => fetch("api/notas").then((r) => r.json()));
  assert.deepEqual(Object.values(notas), ["Mi nota"], "la nota llega al servidor");
  await pc.locator(".ver-nota").click();
  assert(!(await visible(pc, ".nota")), "el botón oculta la nota");
  assert.equal(await pc.evaluate(() => localStorage.getItem("pc-notas-visibles")), "no");
  await pc.locator(".ver-nota").click();

  await pc.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await pc.locator(".copiar").click();
  const copiado = await pc.evaluate(() => navigator.clipboard.readText());
  assert.match(copiado, /\n\nA\) .+\nB\) /, "el portapapeles lleva las opciones con su letra");

  await pc.setViewportSize({ width: 800, height: 800 });
  assert(await visible(pc, ".ver-pagina"), "una ventana estrecha usa el diseño del móvil");
  assert(!(await visible(pc, ".tirador")), "una ventana estrecha no tiene tiradores");
  await pc.screenshot({ path: "capturas/pc-estrecho.png" });
  await pc.setViewportSize({ width: 1280, height: 800 });
  await navegar(pc, "pc");
}

async function abrirSinServidor() {
  const paginas = join(raiz, "avion", "paginas");
  mkdirSync(paginas);
  for (const { fuente } of JSON.parse(readFileSync(join("prueba", "conceptos.json"), "utf8")))
    writeFileSync(join(paginas, `${fuente.pdf.replace(".pdf", "")}-${fuente.pagina}.webp`), hoja);
  const contexto = await navegador.newContext({ viewport: { width: 390, height: 844 } });
  contexto.setDefaultTimeout(8000);
  const page = await contexto.newPage();
  await page.goto("http://127.0.0.1:8691/");
  await page.waitForFunction(() => navigator.serviceWorker.controller);
  const chrome = await contexto.newCDPSession(page);
  const { installabilityErrors } = await chrome.send("Page.getInstallabilityErrors");
  assert.deepEqual(installabilityErrors.map((e) => e.errorId).filter((e) => e !== "in-incognito"), [], "el móvil puede instalar la app");
  await page.locator(".materia[href='/avion/']").click();
  await page.getByText(/^Tipo test \(/).click();
  await page.waitForFunction(async () => (await (await caches.open("datos")).keys()).some((r) => r.url.includes("/paginas/")));
  await contestar(page);
  await hasta(() => lineasDe("avion", "respuestas.jsonl").length === 1);

  servidor.kill();
  await hasta(async () => !(await responde()));
  await page.goto("http://127.0.0.1:8691/");
  await page.locator(".materia[href='/avion/']").click();
  await rejilla(page).getByText("2 / 12").waitFor();
  await contestar(page);
  await page.getByText("Sin red: la respuesta se envía al volver la red.").waitFor();
  await page.locator(".ver-pagina").click();
  await page.waitForFunction(() => document.querySelector<HTMLImageElement>(".pagina img")?.naturalWidth);
  await page.screenshot({ path: "capturas/movil-sin-servidor.png" });
  await page.reload();
  await rejilla(page).getByText("3 / 12").waitFor();
  assert.equal((await guardado(page, "avion-pendientes")).length, 1, "una recarga sin servidor conserva la respuesta");
  assert.equal(await page.evaluate(() => fetch("pdfs/nada.pdf").then(() => "llega", () => "falla")), "falla", "un PDF no sale de la copia");

  servidor = servir();
  await hasta(responde);
  await page.reload();
  await hasta(() => lineasDe("avion", "respuestas.jsonl").length === 2);
  assert.equal(lineasDe("avion", "respuestas.jsonl").length, 2, "la respuesta llega al volver el servidor");
  await contexto.close();
}

try {
  await Promise.all([
    listar("movil", 390, 844),
    listar("pc", 1280, 800),
    pomodoro(),
    desarrollar("movil", 390, 844),
    desarrollar("pc", 1280, 800),
    mixto("mixto-movil", 390, 844),
    mixto("mixto-pc", 1280, 800),
    sinRed(),
    rondaGuardada(),
    sinSaber(),
    sinExamen(),
    conTeclas(),
    conCodigo(),
    conSubida(),
    conBancoVacio(),
    conRepaso(),
    abandonarMixto(),
    enElMovil(),
    enElPc(),
  ]);
  await abrirSinServidor();
  console.log("Todas las pantallas pasan.");
} finally {
  await navegador.close();
  servidor.kill();
  rmSync(estudiantes, { recursive: true });
}
