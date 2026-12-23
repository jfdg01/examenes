<script lang="ts">
  import * as nucleo from "./nucleo/nucleo.js";
  import type { Columnas, Datos, Edicion, Guardado, Hecha, LineaDeDesarrollo, Nota, NotaDeFsrs, Pagina, Par, PreguntaDeDesarrolloDeSesion, PreguntaDeSesion, Respuesta, Resultado, Ronda, RondaGuardada } from "./nucleo/nucleo.js";
  import { aviso, type Marca } from "./Cuadricula.svelte";
  import Desarrollo from "./Desarrollo.svelte";
  import DesarrolloDelSimulacro from "./DesarrolloDelSimulacro.svelte";
  import Final from "./Final.svelte";
  import Hoja from "./Hoja.svelte";
  import Inicio from "./Inicio.svelte";
  import PaginaCompleta from "./PaginaCompleta.svelte";
  import Pregunta, { type Eleccion } from "./Pregunta.svelte";
  import Tiradores from "./Tiradores.svelte";

  // ADR-0007
  const carpeta = location.pathname.split("/")[1];
  const claveObjetivo = `${carpeta}-objetivo`;
  const claveRonda = `${carpeta}-ronda`;
  const clavePendientes = `${carpeta}-pendientes`;
  const clavePendientesDeDesarrollo = `${carpeta}-pendientes-desarrollo`;
  const claveColumnas = `${carpeta}-columnas`;
  const claveNotasVisibles = `${carpeta}-notas-visibles`;
  const claveTapar = `${carpeta}-tapar`;
  const SIN_RED = "Sin red: el inicio usa el historial de este dispositivo.";
  let objetivo = $state(Number(localStorage.getItem(claveObjetivo) ?? 5));
  let datos = $state.raw<Datos | null>(null);
  let error = $state("");
  let seleccion = $state.raw<Par[] | undefined>(undefined);
  const inicio = $derived(datos && nucleo.inicio(datos, seleccion, objetivo, Date.now()));
  const progreso = $derived(datos && nucleo.progreso(datos, seleccion, new Date().getTimezoneOffset(), Date.now()));
  const cifraDeDesarrollo = $derived(datos ? nucleo.cifra_de_desarrollo(datos, seleccion, Date.now()) : undefined);

  const pendientes = <T,>(clave: string): T[] => JSON.parse(localStorage.getItem(clave) ?? "[]");

  let cola = Promise.resolve("");
  function enviarPendientes() {
    return (cola = cola.then(
      async () => (await enviarLista(clavePendientes, "api/respuestas")) || (await enviarLista(clavePendientesDeDesarrollo, "api/desarrollo")),
    ));
  }
  async function enviarLista(clave: string, ruta: string) {
    const enviando = pendientes(clave);
    if (!enviando.length) return "";
    const r = await fetch(ruta, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(enviando),
    }).catch(() => null);
    if (!r) return "Sin red: la respuesta se envía al volver la red.";
    if (!r.ok) return `El servidor responde ${r.status}, y la respuesta sigue en este dispositivo.`;
    localStorage.setItem(clave, JSON.stringify(pendientes(clave).slice(enviando.length)));
    return "";
  }
  addEventListener("online", cargarInicio);

  // ADR-0007
  async function cargarInicio() {
    error = await enviarPendientes();
    try {
      const r = await fetch("api/inicio");
      if (!r.ok) throw new Error(`El servidor responde ${r.status}`);
      const d: Datos = await r.json();
      datos = {
        ...d,
        historial: nucleo.unir(d.historial, pendientes(clavePendientes)),
        historial_de_desarrollo: nucleo.unir_desarrollo(d.historial_de_desarrollo, pendientes(clavePendientesDeDesarrollo)),
      };
      document.title = datos.materia.titulo;
      if (r.headers.has("x-sin-red")) error ||= SIN_RED;
    } catch (e) {
      error = datos ? SIN_RED : (e as Error).message;
    }
  }

  async function arrancar() {
    await cargarInicio();
    if (!datos) return;
    const sinRonda: Guardado = { guardada: new Date(0).toISOString(), ronda: undefined };
    // ADR-0007
    const servidor: Guardado = await fetch("api/ronda")
      .then((r) => (r.ok ? r.json() : sinRonda))
      .catch(() => sinRonda);
    if (ronda.estado !== "Inicio" || desarrollo) return;
    const local = JSON.parse(localStorage.getItem(claveRonda) ?? "null") ?? sinRonda;
    const g = nucleo.gana(servidor, local);
    enviar(g);
    seleccion = g.seleccion;
    const d = nucleo.restaurar_desarrollo(datos, g, Date.now());
    if (d) {
      textos = d.textos;
      hechas = d.hechas;
      modelosAbiertos = d.hechas.map(() => false);
      j = Math.max(0, d.hechas.findIndex((h) => !h));
      desarrollo = d.preguntas;
      return;
    }
    const r = nucleo.restaurar(datos, g, Date.now());
    if (!r) return g.ronda && entregarSinPantalla(g.ronda);
    ({ preguntas, resultados, simulacro, repaso } = r);
    empezarElDesarrolloDelSimulacro(r.desarrollo, r.textos);
    elecciones = preguntas.map(() => null);
    respuestas = preguntas.map((q) => r.respuestas.find((x) => x.id === q.id) ?? null);
    limite = r.limite ?? 0;
    seguir();
  }
  arrancar();

  function entregarSinPantalla(r: RondaGuardada) {
    guardar();
    alHistorial(r.respuestas);
    if (r.simulacro && r.desarrollo) {
      const { ids, textos } = r.desarrollo;
      alDesarrollo(ids.flatMap((id, k) => (textos[k].trim() ? nucleo.responder(id, textos[k], Date.now()) : [])));
    }
  }

  let notas = $state<Record<string, string>>({});
  // ADR-0007
  fetch("api/notas")
    .then((r) => r.json())
    .then((n) => (notas = n))
    .catch(() => {});
  let notasVisibles = $state(
    (localStorage.getItem(claveNotasVisibles) ?? (matchMedia("(min-width: 900px)").matches ? "si" : "no")) === "si",
  );
  function alternarNotas() {
    notasVisibles = !notasVisibles;
    localStorage.setItem(claveNotasVisibles, notasVisibles ? "si" : "no");
  }

  let tapar = $state(localStorage.getItem(claveTapar) === "si");
  function alternarTapar() {
    tapar = !tapar;
    localStorage.setItem(claveTapar, tapar ? "si" : "no");
  }

  const temporizadores: Record<string, ReturnType<typeof setTimeout>> = {};
  function anotar(id: string, texto: string) {
    notas[id] = texto;
    clearTimeout(temporizadores[id]);
    temporizadores[id] = setTimeout(async () => {
      // ADR-0007
      const r = await fetch("api/notas", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ id, texto } satisfies Nota),
      }).catch(() => null);
      if (!r?.ok) error = "La nota no llegó al servidor, y sigue solo en esta pantalla.";
    }, 500);
  }

  function enviar(g: Guardado, alServidor = true) {
    localStorage.setItem(claveRonda, JSON.stringify(g));
    // ADR-0007
    if (alServidor) fetch("api/ronda", { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify(g) }).catch(() => {});
  }

  function guardar(alServidor = true) {
    if (alServidor) clearTimeout(guardado);
    const guardada = new Date().toISOString();
    if (desarrollo) {
      const ids = desarrollo.map((q) => q.id);
      return enviar({ guardada, ronda: { ids, resultados: [], respuestas: [], simulacro: false, limite: undefined, desarrollo: { ids, textos, hechas } }, seleccion }, alServidor);
    }
    enviar({ guardada, ronda: ronda.estado === "Pregunta" ? aGuardar() : undefined, seleccion }, alServidor);
  }

  function aGuardar(): RondaGuardada {
    const conDesarrollo = desarrolloDelSimulacro.length ? { ids: desarrolloDelSimulacro.map((q) => q.id), textos: textosDelSimulacro, hechas: [] } : undefined;
    return {
      ids: preguntas.map((q) => q.id),
      resultados,
      respuestas: respuestas.filter((r) => r !== null),
      simulacro,
      repaso,
      limite: simulacro ? limite : undefined,
      desarrollo: conDesarrollo,
    };
  }

  let ronda = $state<Ronda>({ estado: "Inicio" });
  let preguntas = $state.raw<PreguntaDeSesion[]>([]);
  let i = $state(0);
  let elecciones = $state<(Eleccion | null)[]>([]);
  let respuestas: (Respuesta | null)[] = [];
  const eleccion = $derived(elecciones[i] ?? null);
  let simulacro = $state(false);
  let repaso = $state(false);
  const quedan = $derived(repaso ? new Set(preguntas.filter((_, k) => resultados[k] === undefined).map((p) => p.id)).size : undefined);
  const delSimulacro = $derived(
    simulacro ? preguntas.filter((_, k) => resultados[k] === "Fallo" || resultados[k] === "Blanco").map((p) => p.id) : [],
  );
  let resultados = $state<(Resultado | undefined)[]>([]);
  let revisando = $state(false);
  const final = $derived(ronda.estado === "Final");
  const contestada = $derived(revisando || (ronda.estado === "Pregunta" && ronda.contestada));
  const marcas: Marca[] = $derived(
    preguntas.map((_, k) => {
      const r = resultados[k];
      if (r == null) return final ? "blanco" : "falta";
      if (simulacro && !final) return "contestada";
      return r === "Acierto" ? "acierto" : r === "Fallo" ? "fallo" : "blanco";
    }),
  );
  let limite = 0;
  let reloj: ReturnType<typeof setInterval> | undefined;
  let restante = $state(0);

  let columnas = $state<Columnas>(JSON.parse(localStorage.getItem(claveColumnas) ?? "null") ?? nucleo.columnas());
  let abiertas = $state(false);
  let pagina = $state(false);
  function verPagina() {
    history.pushState({ pagina: true }, "");
    pagina = true;
  }
  addEventListener("popstate", () => (pagina = false));

  const q = $derived(preguntas[i]);

  let precargadas: HTMLImageElement[] = [];
  $effect(() => {
    precargadas = [...new Set(preguntas.flatMap((p) => (p.pagina ? [p.pagina.imagen] : [])))].map((src) => {
      const img = new Image();
      img.src = src;
      return img;
    });
  });

  function empezar(tipo: "sesion" | "simulacro" | "repaso", solo?: string[]) {
    if (!datos) return;
    const ahora = Date.now();
    if (tipo === "simulacro") {
      const s = nucleo.simulacro(datos, seleccion, ahora);
      if (!s) return;
      preguntas = s.preguntas;
      limite = ahora + s.segundos * 1000;
      empezarElDesarrolloDelSimulacro(s.desarrollo, s.desarrollo.map(() => ""));
    } else {
      preguntas = tipo === "repaso" ? nucleo.repaso(datos, seleccion, solo, ahora) : nucleo.sesion(datos, seleccion, ahora);
      empezarElDesarrolloDelSimulacro([], []);
    }
    simulacro = tipo === "simulacro";
    repaso = tipo === "repaso";
    resultados = preguntas.map(() => undefined);
    elecciones = preguntas.map(() => null);
    respuestas = preguntas.map(() => null);
    revisando = false;
    seguir();
    guardar();
  }

  function seguir() {
    i = resultados.findIndex((r) => r === undefined);
    if (i < 0) i = preguntas.length;
    enDesarrollo = desarrolloDelSimulacro.length && resultados.every((r) => r === undefined) ? 0 : -1;
    abiertas = false;
    error = "";
    if (i >= preguntas.length) return terminar();
    ronda = { estado: "Pregunta", contestada: false };
    if (simulacro) {
      reloj = setInterval(contar, 1000);
      contar();
    }
  }

  function contar() {
    restante = nucleo.restante(limite, Date.now());
    if (!restante) terminar();
  }

  function terminar() {
    if (ronda.estado === "Final") return;
    clearInterval(reloj);
    ronda = { estado: "Final" };
    entregar(true);
    guardar();
  }

  async function contestar(opcion: number | null) {
    const correccion = nucleo.corregir(q, opcion, Date.now());
    const respuesta = correccion.respuesta;
    elecciones[i] = { opcion, correccion };
    ronda = { estado: "Pregunta", contestada: true };
    resultados[i] = respuesta.resultado;
    if (simulacro) respuestas[i] = respuesta;
    const envio = simulacro ? undefined : alHistorial([respuesta]);
    if (repaso) volverAPreguntar();
    guardar();
    await envio;
  }

  function volverAPreguntar() {
    const v = nucleo.vuelta(datos!, aGuardar(), i, Date.now());
    if (!v) return;
    preguntas = [...preguntas.slice(0, v.sitio), v.pregunta, ...preguntas.slice(v.sitio)];
    resultados.splice(v.sitio, 0, undefined);
    elecciones.splice(v.sitio, 0, null);
    respuestas.splice(v.sitio, 0, null);
  }

  async function alHistorial(nuevas: Respuesta[]) {
    if (!nuevas.length) return;
    localStorage.setItem(clavePendientes, JSON.stringify([...pendientes<Respuesta>(clavePendientes), ...nuevas]));
    datos = { ...datos!, historial: nucleo.unir(datos!.historial, nuevas) };
    error = await enviarPendientes();
  }

  function entregar(alTerminar = false) {
    const nuevas = respuestas.filter((r) => r !== null);
    respuestas = respuestas.map(() => null);
    alHistorial(nuevas);
    if (desarrolloEntregado) return;
    desarrolloEntregado = true;
    const ahora = Date.now();
    const lineas = desarrolloDelSimulacro.flatMap((q, k) => {
      const texto = textosDelSimulacro[k];
      if (!alTerminar && !texto.trim()) return [];
      const l = nucleo.responder(q.id, texto, ahora);
      tsDelSimulacro[k] = l[0].ts;
      notasDelSimulacro[k] = texto.trim() ? undefined : "Again";
      return l;
    });
    alDesarrollo(lineas);
  }

  let desarrolloDelSimulacro = $state.raw<PreguntaDeDesarrolloDeSesion[]>([]);
  let textosDelSimulacro = $state<string[]>([]);
  let tsDelSimulacro: string[] = [];
  let notasDelSimulacro = $state<(NotaDeFsrs | undefined)[]>([]);
  let desarrolloEntregado = false;
  let enDesarrollo = $state(-1);
  const nota = $derived(
    final && simulacro && datos
      ? nucleo.nota({ preguntas: preguntas.length, resultados: resultados.filter((r) => r !== undefined), desarrollo: notasDelSimulacro }, datos.materia)
      : undefined,
  );
  const ganado = $derived(
    final && !simulacro && datos
      ? nucleo.ganado(datos, seleccion, resultados.filter((r) => r !== undefined).length, objetivo, Date.now())
      : undefined,
  );
  const marcasDeLaRonda: Marca[] = $derived([...textosDelSimulacro.map((t): Marca => (t.trim() ? "contestada" : "blanco")), ...marcas]);
  function empezarElDesarrolloDelSimulacro(qs: PreguntaDeDesarrolloDeSesion[], ts: string[]) {
    desarrolloDelSimulacro = qs;
    textosDelSimulacro = ts;
    tsDelSimulacro = qs.map(() => "");
    notasDelSimulacro = [];
    desarrolloEntregado = false;
  }
  function irEnLaRonda(k: number) {
    if (k >= desarrolloDelSimulacro.length) return ir(k - desarrolloDelSimulacro.length);
    enDesarrollo = k;
    avisar = false;
  }
  function escribirEnElSimulacro(texto: string) {
    textosDelSimulacro[enDesarrollo] = texto;
    guardarLuego();
  }
  function corregirDelSimulacro(k: number, n: NotaDeFsrs) {
    notasDelSimulacro[k] = n;
    alDesarrollo([nucleo.corregir_respuesta(desarrolloDelSimulacro[k].id, tsDelSimulacro[k], n, Date.now())]);
  }

  function ir(k: number) {
    enDesarrollo = -1;
    i = k;
    avisar = false;
    abiertas = false;
    if (!revisando) ronda = { estado: "Pregunta", contestada: resultados[k] !== undefined };
  }

  const todas = $derived(resultados.every((r) => r !== undefined));
  const etiqueta = $derived(revisando ? "Resultado" : todas || i === preguntas.length - 1 ? "Terminar" : "Siguiente");
  function siguiente() {
    if (revisando) revisando = false;
    else if (todas || i + 1 >= preguntas.length) intentarTerminar();
    else ir(i + 1);
  }

  let avisar = $state(false);
  const faltan = $derived(resultados.filter((r) => r === undefined).length);
  function intentarTerminar() {
    const falta = resultados.findIndex((r) => r === undefined);
    if (falta < 0) return terminar();
    ir(falta);
    avisar = true;
  }

  async function editar(edicion: Edicion): Promise<string> {
    const e = nucleo.editar(datos!, q, edicion);
    if (!e) return "La pregunta ya no está en el banco: recarga la página.";
    // ADR-0007
    const r = await fetch("api/preguntas", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(e.banco),
    }).catch(() => null);
    if (!r) return "Sin red: la edición no llegó al servidor.";
    if (r.status === 422) {
      const errores = await r.json().then((i: { errores: string[] }) => i.errores, () => []);
      if (errores.length) return errores.join("\n");
    }
    if (!r.ok) return `El servidor responde ${r.status}, y la pregunta sigue como estaba.`;
    const k = i;
    datos = { ...datos!, banco: datos!.banco.map((b) => (b.id === e.banco.id ? e.banco : b)) };
    preguntas = preguntas.map((p, j) => (j === k ? e.ronda : p));
    return "";
  }

  let desarrollo = $state.raw<PreguntaDeDesarrolloDeSesion[] | null>(null);
  let textos = $state<string[]>([]);
  let hechas = $state<(Hecha | undefined)[]>([]);
  let j = $state(0);
  let modelosAbiertos = $state<boolean[]>([]);
  let paginaDeDesarrollo = $state.raw<Pagina | null>(null);

  function empezarDesarrollo() {
    if (!datos) return;
    const preguntas = nucleo.sesion_de_desarrollo(datos, seleccion, Date.now());
    if (!preguntas.length) return;
    textos = preguntas.map(() => "");
    hechas = preguntas.map(() => undefined);
    modelosAbiertos = preguntas.map(() => false);
    j = 0;
    error = "";
    desarrollo = preguntas;
    guardar();
  }

  let guardado: ReturnType<typeof setTimeout> | undefined;
  function escribir(texto: string) {
    textos[j] = texto;
    guardarLuego();
  }
  function guardarLuego() {
    guardar(false);
    clearTimeout(guardado);
    guardado = setTimeout(() => guardar(), 500);
  }

  function responder(hecha: Hecha, lineas: LineaDeDesarrollo[]) {
    if (!desarrollo) return;
    const q = desarrollo[j];
    const vuelve = { Again: q.vuelve_tras_again, Hard: q.vuelve_tras_hard, Good: q.vuelve_tras_good, SinCorregir: q.vuelve }[hecha];
    desarrollo = desarrollo.map((p, k) => (k === j ? { ...p, vuelve } : p));
    hechas[j] = hecha;
    const n = hechas.length;
    const siguiente = [...Array(n).keys()].map((k) => (j + 1 + k) % n).find((k) => !hechas[k]);
    if (siguiente === undefined) desarrollo = null;
    else j = siguiente;
    guardar();
    alDesarrollo(lineas);
  }

  async function alDesarrollo(lineas: LineaDeDesarrollo[]) {
    if (!lineas.length) return;
    localStorage.setItem(clavePendientesDeDesarrollo, JSON.stringify([...pendientes<LineaDeDesarrollo>(clavePendientesDeDesarrollo), ...lineas]));
    datos = { ...datos!, historial_de_desarrollo: nucleo.unir_desarrollo(datos!.historial_de_desarrollo, lineas) };
    error = await enviarPendientes();
  }

  function volver() {
    clearInterval(reloj);
    entregar();
    cargarInicio();
    ronda = { estado: "Inicio" };
    guardar();
  }

  function abandonar() {
    if (desarrollo) {
      if (!confirm("¿Abandonar la sesión de desarrollo? Las notas quedan en el historial.")) return;
      desarrollo = null;
      guardar();
      return;
    }
    if (revisando) return void (revisando = false);
    const que = simulacro ? "el simulacro" : repaso ? "el repaso" : "la sesión";
    if (confirm(`¿Abandonar ${que}? Las respuestas quedan en el historial.`)) volver();
  }
</script>

{#if desarrollo}
  {@const p = desarrollo[j]}
  {#key j}
    <Desarrollo
      q={p}
      i={j}
      total={desarrollo.length}
      texto={textos[j]}
      hecha={hechas[j]}
      solucion={modelosAbiertos[j] || !!hechas[j]}
      nota={notas[p.id] ?? ""}
      {notasVisibles}
      {error}
      ontexto={escribir}
      onsolucion={() => (modelosAbiertos[j] = true)}
      oncalificar={(n) => responder(n, nucleo.calificar(p.id, textos[j], n, Date.now()))}
      oncorregirluego={() => responder("SinCorregir", nucleo.responder(p.id, textos[j], Date.now()))}
      onir={(k) => (j = k)}
      onnota={(t) => anotar(p.id, t)}
      onnotasvisibles={alternarNotas}
      onverpagina={(g) => {
        paginaDeDesarrollo = g;
        verPagina();
      }}
      onabandonar={abandonar}
    />
  {/key}
  {#if pagina && paginaDeDesarrollo}<PaginaCompleta pagina={paginaDeDesarrollo} oncerrar={() => history.back()} />{/if}
{:else if ronda.estado === "Inicio"}
  <Inicio
    {inicio}
    {progreso}
    desarrollo={cifraDeDesarrollo}
    ondesarrollo={empezarDesarrollo}
    {objetivo}
    {error}
    onobjetivo={(o) => localStorage.setItem(claveObjetivo, String((objetivo = o)))}
    onempezar={empezar}
    onseleccion={(s) => {
      seleccion = s;
      guardar();
    }}
  />
{:else if ronda.estado === "Pregunta" && enDesarrollo >= 0}
  {#key enDesarrollo}
    <DesarrolloDelSimulacro
      q={desarrolloDelSimulacro[enDesarrollo]}
      i={enDesarrollo}
      total={marcasDeLaRonda.length}
      {restante}
      texto={textosDelSimulacro[enDesarrollo]}
      marcas={marcasDeLaRonda}
      ontexto={escribirEnElSimulacro}
      onir={irEnLaRonda}
      onterminar={intentarTerminar}
      onabandonar={abandonar}
    />
  {/key}
{:else if ronda.estado === "Pregunta" || revisando}
  {@const antes = revisando ? 0 : desarrolloDelSimulacro.length}
  <div
    class="flex h-dvh flex-col text-[14px]/[1.45] [-webkit-tap-highlight-color:transparent] pc:ml-(--l) pc:text-[15px]/[1.5] pc:box-border pc:grid pc:h-auto pc:w-[calc(var(--r)-var(--l))] pc:grid-cols-[calc(var(--s)-var(--l)-48px)_1fr] pc:grid-rows-[auto_auto_1fr] pc:content-start pc:items-start pc:gap-x-12 pc:px-6 pc:py-4 pc:[grid-template-areas:'cabeza_hoja'_'izq_hoja'_'pie_hoja']"
    style:--l="{columnas.l * 100}vw"
    style:--s="{columnas.s * 100}vw"
    style:--r="{columnas.r * 100}vw"
  >
    {#key i}
    <Pregunta
      {q}
      i={antes + i}
      total={antes + preguntas.length}
      {simulacro}
      {quedan}
      {restante}
      {eleccion}
      {contestada}
      {abiertas}
      nota={notas[q.id] ?? ""}
      {notasVisibles}
      {tapar}
      ontapar={alternarTapar}
      teclado={!pagina}
      error={error || (avisar && faltan ? aviso(faltan) : "")}
      onabandonar={abandonar}
      oncontestar={contestar}
      onabiertas={() => (abiertas = !abiertas)}
      onnota={(t) => anotar(q.id, t)}
      onnotasvisibles={alternarNotas}
      onverpagina={verPagina}
      onsiguiente={siguiente}
      corregida={!simulacro || final}
      revision={revisando}
      marcas={revisando ? marcas : marcasDeLaRonda}
      oneditar={editar}
      onir={(k) => (revisando ? ir(k) : irEnLaRonda(k))}
      onterminar={intentarTerminar}
      {etiqueta}
    >
      <Hoja {q} vuelve={!contestada || (simulacro && !final) ? undefined : preguntas.some((p, k) => k > i && p.id === q.id) ? "vuelve en este repaso" : (eleccion?.correccion.vuelve ?? q.vuelve)} onsiguiente={siguiente} {etiqueta} />
    </Pregunta>
    {/key}
    <Tiradores
      onmover={(k, x) => (columnas = nucleo.mover(columnas, k, x))}
      onsoltar={() => localStorage.setItem(claveColumnas, JSON.stringify(columnas))}
    />
  </div>
  {#if pagina && q.pagina}<PaginaCompleta pagina={q.pagina} oncerrar={() => history.back()} />{/if}
{:else}
  <Final
    {simulacro}
    {repaso}
    falladas={delSimulacro.length}
    onrepasar={() => empezar("repaso", delSimulacro)}
    {nota}
    {ganado}
    {objetivo}
    desarrollo={desarrolloDelSimulacro.map((q, k) => ({ q, texto: textosDelSimulacro[k], nota: notasDelSimulacro[k] }))}
    oncorregir={corregirDelSimulacro}
    {error}
    onvolver={volver}
    {marcas}
    onrevisar={(k) => {
      revisando = true;
      i = k;
    }}
  />
{/if}
