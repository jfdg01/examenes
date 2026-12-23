<script lang="ts" module>
  import type { Correccion, Edicion, PreguntaDeSesion } from "./nucleo/nucleo.js";
  import Pomodoro from "./Pomodoro.svelte";
  import Texto from "./Texto.svelte";

  const OJO_CERRADO = "M3 3l18 18M10.6 5.1A10 10 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3.2 4.1M6.6 6.6A17 17 0 0 0 2 12s3.5 7 10 7a10 10 0 0 0 5.4-1.6M9.9 9.9a3 3 0 0 0 4.2 4.2";

  export type Eleccion = { opcion: number | null; correccion: Correccion };
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  import { fly, slide } from "svelte/transition";
  import { MediaQuery } from "svelte/reactivity";
  import Cuadricula, { aviso, type Marca } from "./Cuadricula.svelte";

  let {
    q,
    i,
    total,
    simulacro,
    quedan,
    restante,
    eleccion,
    contestada,
    abiertas,
    nota,
    notasVisibles,
    tapar,
    ontapar,
    teclado,
    error,
    children,
    onabandonar,
    oncontestar,
    onabiertas,
    onnota,
    onnotasvisibles,
    onverpagina,
    onsiguiente,
    corregida,
    revision,
    marcas,
    oneditar,
    onir,
    onterminar,
    etiqueta,
  }: {
    q: PreguntaDeSesion;
    i: number;
    total: number;
    simulacro: boolean;
    quedan: number | undefined;
    restante: number;
    eleccion: Eleccion | null;
    contestada: boolean;
    abiertas: boolean;
    nota: string;
    notasVisibles: boolean;
    tapar: boolean;
    ontapar: () => void;
    teclado: boolean;
    error: string;
    children: Snippet;
    onabandonar: () => void;
    oncontestar: (opcion: number | null) => void;
    onabiertas: () => void;
    onnota: (texto: string) => void;
    onnotasvisibles: () => void;
    onverpagina: () => void;
    onsiguiente: () => void;
    corregida: boolean;
    revision: boolean;
    marcas: Marca[];
    oneditar: (edicion: Edicion) => Promise<string>;
    onir: (k: number) => void;
    onterminar: () => void;
    etiqueta: string;
  } = $props();

  const flecha = "cursor-pointer rounded-[10px] border-2 border-linea bg-tarjeta whitespace-nowrap px-3 py-2.5 text-[14px] text-texto disabled:cursor-default disabled:opacity-30";
  let cuadricula = $state(false);
  let borrador = $state<Edicion | null>(null);
  let errorDeLaEdicion = $state("");
  const enBlanco = $derived(!!borrador && [borrador.pregunta, ...borrador.opciones.flatMap((o) => [o.texto, o.explicacion])].some((t) => !t.trim()));
  function editar() {
    errorDeLaEdicion = "";
    borrador = borrador ? null : { pregunta: q.pregunta, opciones: q.opciones.map((o) => ({ ...o })) };
  }
  function ir(k: number) {
    cuadricula = false;
    onir(k);
  }

  let copiada = $state(false);
  async function copiar() {
    if (!(await navigator.clipboard.writeText(q.copiar).then(() => true, () => false))) return;
    copiada = true;
    setTimeout(() => (copiada = false), 1000);
  }

  let mas = $state(false);
  let menu: HTMLElement;
  const accion = "flex h-7 w-8 shrink-0 cursor-pointer items-center justify-center rounded-md border bg-tarjeta text-[12px]";
  const fija = $derived(contestada && corregida);
  const conPagina = $derived(fija && !!q.pagina);
  // ADR-0011
  const enBlancoTexto = $derived(simulacro ? "En blanco" : "No la sé");
  let vistas = $state<number[]>([]);
  const pc = new MediaQuery("(min-width: 900px)");
  const quieto = new MediaQuery("(prefers-reduced-motion: reduce)");
  const despliegue = $derived(quieto.current ? 0 : 220);
  let destapadas = $state(false);
  const tapadas = $derived(tapar && !destapadas && !contestada && !simulacro);

  const teclas = ["1z", "2x", "3c", "4v", "5b"];
  function pulsar(ev: KeyboardEvent) {
    if (!teclado || borrador || cuadricula || ev.repeat || ev.ctrlKey || ev.altKey || ev.metaKey) return;
    if ((ev.target as HTMLElement).closest("input, textarea")) return;
    const k = teclas.findIndex((t) => t.includes(ev.key.toLowerCase()));
    const elige = k >= 0 && k < q.opciones.length;
    if (ev.key !== " " && !elige) return;
    ev.preventDefault();
    if (tapadas) destapadas = true;
    else if (elige) !fija && oncontestar(k);
    else if (contestada && !(simulacro && etiqueta === "Terminar")) onsiguiente();
  }
  const otras = $derived(q.opciones.length - (eleccion?.opcion == null || eleccion.opcion === q.correcta ? 1 : 2));
</script>

<svelte:window onclick={(ev) => mas && !menu.contains(ev.target as Node) && (mas = false)} onkeydown={pulsar} />

<div class="pc:sticky pc:top-0 pc:z-5 pc:-mt-4 pc:bg-fondo pc:pt-4 pc:pb-3 pc:[grid-area:cabeza]">
  <p
    class="m-0 flex items-center gap-2 px-3.5 pt-2 pb-1.5 text-[12px] whitespace-nowrap text-tenue pc:gap-1.5 pc:px-0 pc:pt-0 pc:pb-2.5 pc:text-[13px]"
  >
    <span class="donde min-w-0 flex-1 leading-tight whitespace-normal pc:truncate">
      {#if revision}Revisión · {q.apartado}
      {:else if simulacro}{Math.floor(restante / 60)}:{String(restante % 60).padStart(2, "0")} · {q.apartado}
      {:else}{q.apartado} · {q.probabilidad}{/if}
    </span>
    {#if !simulacro}<Pomodoro />{/if}
    <span class="relative flex pc:contents" bind:this={menu}>
    <button
      class={[accion, "pc:hidden", borrador ? "border-acento text-acento" : copiada ? "border-acierto text-acierto" : "border-linea text-tenue"]}
      title="Más"
      onclick={() => (mas = !mas)}
    >
      {@render icono(14, "M5 12h.01M12 12h.01M19 12h.01", 3)}
    </button>
    <span
      class={["absolute top-full right-0 z-30 mt-1 gap-1.5 rounded-lg border border-linea bg-tarjeta p-1.5 shadow-lg pc:contents", mas ? "flex" : "hidden"]}
      onclick={() => (mas = false)}
      role="none"
    >
    <button
      class={[accion, borrador ? "border-acento text-acento" : "border-linea text-tenue"]}
      title="Editar la pregunta"
      onclick={editar}
    >
      {@render icono(14, "M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z")}
    </button>
    <button
      class={["ver-nota", accion, notasVisibles ? "border-acento text-acento" : "border-linea text-tenue"]}
      title="Mostrar u ocultar la nota"
      onclick={onnotasvisibles}
    >
      {@render icono(14, "M15.5 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V8.5zM15 3v4a2 2 0 0 0 2 2h4M7 13h7M7 17h4")}
    </button>
    {#if !simulacro && !revision}
      <button
        class={[accion, tapar ? "border-acento text-acento" : "border-linea text-tenue"]}
        title="Tapar las opciones"
        aria-pressed={tapar}
        onclick={ontapar}
      >
        {@render icono(14, OJO_CERRADO)}
      </button>
    {/if}
    <button
      class={["copiar", accion, copiada ? "border-acierto text-acierto" : "border-linea text-tenue"]}
      title="Copiar la pregunta y las opciones"
      onclick={copiar}
    >
      {@render icono(14, "M5 15V5a2 2 0 0 1 2-2h10M11 9h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-8a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2z")}
    </button>
    </span>
    </span>
    <button
      class={[accion, "border-linea text-tenue hover:border-fallo hover:text-fallo"]}
      title={revision ? "Volver al resultado" : "Abandonar"}
      onclick={onabandonar}
    >
      {@render icono(14, "M6 6l12 12M18 6L6 18", 2.5)}
    </button>
  </p>
  <div class="h-[3px] bg-linea"><i class="block h-full bg-aviso" style:width="{(100 * (i + 1)) / total}%"></i></div>
</div>
<div class="min-h-0 flex-1 overflow-auto px-3.5 py-3 pc:contents">
  <div class="pc:[grid-area:izq]">
    {#if borrador}
      {@const campo = "mb-2 block w-full resize-y rounded-[10px] border-2 bg-tarjeta p-2.5 text-[14px] pc:text-[15px]"}
      <p class="m-0 mb-1 text-[12px] text-tenue">El enunciado</p>
      <textarea class={[campo, "border-acento font-semibold"]} rows="3" bind:value={borrador.pregunta}></textarea>
      {#each borrador.opciones as _, k (k)}
        <p class="m-0 mb-1 text-[12px] {k === q.correcta ? 'text-acierto' : 'text-tenue'}">{k === q.correcta ? "La correcta" : "Un distractor"}</p>
        <textarea class={[campo, k === q.correcta ? "border-acierto" : "border-linea"]} rows="2" bind:value={borrador.opciones[k].texto}></textarea>
        <textarea class={[campo, "-mt-1 border-linea text-[13px] text-tenue pc:text-[14px]"]} rows="2" placeholder="Su explicación" bind:value={borrador.opciones[k].explicacion}></textarea>
      {/each}
      <div class="mt-1 mb-3 grid grid-cols-2 gap-2">
        <button class="cursor-pointer rounded-[10px] border-2 border-linea bg-tarjeta p-3 text-[14px]" onclick={() => (borrador = null)}>Cancelar</button>
        <button
          class="cursor-pointer rounded-[10px] bg-acento p-3 text-[14px] font-semibold text-sobre-acento disabled:cursor-default disabled:bg-linea disabled:text-tenue"
          disabled={enBlanco}
          onclick={async () => {
            errorDeLaEdicion = await oneditar(borrador!);
            if (!errorDeLaEdicion) borrador = null;
          }}>Guardar</button
        >
      </div>
      {#if enBlanco}<p class="m-0 mb-3 text-[12px] text-aviso">Ningún texto va en blanco.</p>{/if}
      {#if errorDeLaEdicion}<p class="m-0 mb-3 text-[12px] whitespace-pre-line text-aviso">{errorDeLaEdicion}</p>{/if}
    {:else}
    <p class="mt-1 mb-3.5 text-[16px]/[1.4] font-semibold pc:mt-1.5 pc:mb-[18px] pc:text-[19px]/[1.5]"><Texto texto={q.pregunta} /></p>
    {#if tapadas}
      <button
        class="mb-2 w-full cursor-pointer rounded-[10px] border-2 border-linea bg-tarjeta px-3 py-10 text-[14px] pc:mb-2.5 pc:rounded-xl pc:text-[15px]"
        onclick={() => (destapadas = true)}>Ver las opciones</button
      >
    {/if}
    {#each tapadas ? [] : q.opciones as opcion, k (k)}
      {@const marca = !contestada ? "" : !corregida ? (k === eleccion?.opcion ? "elegida" : "") : k === q.correcta ? "acierto" : k === eleccion?.opcion ? "fallo" : ""}
      {@const resto = contestada && corregida && !marca}
      {@const explicada = fija && (!resto || abiertas || vistas.includes(k))}
      {#if !resto || abiertas || pc.current}
      <div
        transition:slide={{ duration: pc.current ? 0 : despliegue }}
        class={[
          "opcion mb-2 overflow-hidden rounded-[10px] border-2 pc:mb-2.5 pc:rounded-xl",
          marca === "acierto"
            ? "border-acierto bg-[color-mix(in_srgb,var(--color-acierto)_18%,var(--color-fondo))]"
            : marca === "fallo"
              ? "border-fallo bg-[color-mix(in_srgb,var(--color-fallo)_18%,var(--color-fondo))]"
              : marca === "elegida"
                ? "border-acento bg-[color-mix(in_srgb,var(--color-acento)_18%,var(--color-fondo))]"
                : "border-linea bg-tarjeta",
          resto && "opacity-50 pc:opacity-100",
          "flex",
        ]}
      >
        <button
          class="flex-1 cursor-pointer px-3 py-[11px] text-left text-[13.5px] disabled:cursor-default pc:p-3.5 pc:text-[15px]"
          disabled={fija}
          onclick={() => oncontestar(k)}
          ><Texto texto={opcion.texto} />{#if explicada}<span class="explicacion block" transition:slide={{ duration: pc.current ? despliegue : 0 }}
              ><span class="mt-2 block border-t border-linea pt-2 text-[12.5px] text-tenue pc:text-[13.5px]"><Texto texto={opcion.explicacion} /></span></span
            >{/if}</button
        >
        {#if !fija}
          <span class="w-12 shrink-0 pc:w-16"></span>
        {:else if resto && !abiertas}
          {@const vista = vistas.includes(k)}
          <button
            class={["ver-explicacion flex w-12 shrink-0 cursor-pointer items-center justify-center hover:text-texto pc:w-16", vista ? "text-texto" : "text-tenue"]}
            title={vista ? "Ocultar la explicación" : "Ver la explicación"}
            onclick={() => (vistas = vista ? vistas.filter((v) => v !== k) : [...vistas, k])}
          >
            {@render icono(20, vista ? OJO_CERRADO : "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12zM12 9a3 3 0 1 0 0 6a3 3 0 1 0 0-6")}
          </button>
        {:else}
          <span class="flex w-12 shrink-0 items-center justify-center pc:w-16">
            {#if marca && marca !== "elegida"}
              <span class={["icono flex", marca === "acierto" ? "text-acierto" : "text-fallo"]}>
                {@render icono(24, `M12 2a10 10 0 1 0 0 20a10 10 0 1 0 0-20${marca === "acierto" ? "M7.5 12.5l3 3 6-6.5" : "M8.5 8.5l7 7M15.5 8.5l-7 7"}`, 2.5)}
              </span>
            {/if}
          </span>
        {/if}
      </div>
      {/if}
    {/each}
    {#if !fija}
      {@render botonEnBlanco()}
      <p class="m-0 mb-2.5 text-center text-[11.5px] text-tenue pc:mb-4 pc:text-[13px]">{@render ayuda()}</p>
    {/if}
    {#if contestada && !corregida}
      <p class="mb-2.5 text-[13px] text-tenue">La respuesta queda guardada, y cambia hasta terminar. La corrección sale al final.</p>
    {/if}
    {#if corregida && contestada}
      <button
        class="chip mb-2 w-full cursor-pointer rounded-lg border border-dashed border-linea px-2.5 py-1.5 text-[12px] text-tenue pc:hidden"
        onclick={onabiertas}
      >
        {abiertas ? "ocultar las otras" : `ver las otras ${otras} opciones`}
      </button>
    {/if}
    {/if}
    {#if notasVisibles && !borrador}
      <textarea
        class="nota mt-3 mb-3 block w-full resize-y rounded-[10px] border-2 border-linea bg-tarjeta p-2.5 text-[13px] pc:mt-4 pc:mb-2.5 pc:rounded-xl pc:p-3 pc:text-[14px]"
        rows="3"
        placeholder="La nota de esta pregunta"
        value={nota}
        oninput={(e) => onnota(e.currentTarget.value)}
      ></textarea>
    {/if}
  </div>
  {#if !borrador}{@render children()}{/if}
</div>
<div class="border-t-2 border-linea px-3.5 pt-2.5 pb-[calc(10px+env(safe-area-inset-bottom))] pc:sticky pc:bottom-0 pc:border-t-0 pc:bg-fondo pc:px-0 pc:pt-3 pc:pb-4 pc:[grid-area:pie]">
  <div class={["grid gap-2 pc:hidden", conPagina ? "grid-cols-[auto_auto_1fr]" : "grid-cols-[1fr_auto_1fr]"]}>
    <button
      class={["ver-pagina flex cursor-pointer items-center gap-1.5 rounded-[10px] border-2 border-linea bg-tarjeta px-3 text-[13px] whitespace-nowrap", !conPagina && "invisible"]}
      onclick={onverpagina}
    >
      {@render icono(16, "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6M8 13h8M8 17h8")} pág. {q.pagina?.numero}
    </button>
    {@render rejilla()}
    <button
      class={["min-w-0 cursor-pointer rounded-[10px] bg-acento px-2 py-3.5 text-[15px] font-semibold whitespace-nowrap text-sobre-acento", !contestada && "invisible"]}
      onclick={onsiguiente}>{etiqueta}</button
    >
  </div>
  <div class="hidden gap-2 pc:grid pc:grid-cols-[1fr_auto_1fr]">
    <button class={flecha} disabled={i === 0} onclick={() => onir(i - 1)}>‹ Anterior</button>
    {@render rejilla()}
    <button class={flecha} disabled={i === total - 1} onclick={() => onir(i + 1)}>Siguiente ›</button>
  </div>
  {#if error}<p class="m-0 mt-1 text-center text-[12px] text-aviso pc:text-left">{error}</p>{/if}
</div>

{#if cuadricula}
  <button class="fixed inset-0 z-10 cursor-default bg-black/50" aria-label="Cerrar" onclick={() => (cuadricula = false)}></button>
  <div
    class="fixed inset-x-0 bottom-0 z-20 mx-auto max-w-[560px] rounded-t-xl bg-fondo p-3.5 pb-[calc(14px+env(safe-area-inset-bottom))] shadow-xl"
    transition:fly={{ y: 300, duration: 200 }}
  >
    <Cuadricula {marcas} {i} onir={ir} />
    {#if !revision}
      {@const faltan = marcas.filter((m) => m === "falta").length}
      <button
        class="mt-3.5 w-full cursor-pointer rounded-[10px] bg-acento p-3 text-[14px] font-semibold text-sobre-acento disabled:cursor-default disabled:bg-linea disabled:text-tenue"
        disabled={faltan > 0}
        onclick={() => {
          cuadricula = false;
          onterminar();
        }}>Terminar {simulacro ? "el simulacro" : quedan === undefined ? "la sesión" : "el repaso"}</button
      >
      {#if faltan}
        <p class="mt-2 mb-0 text-center text-[12px] text-aviso">
          {aviso(faltan)}
        </p>
      {/if}
    {/if}
  </div>
{/if}

{#snippet botonEnBlanco()}
  <!-- ADR-0011 -->
  <button class="mb-2 w-full cursor-pointer rounded-xl border-2 border-dashed border-linea p-3 text-tenue pc:mb-3" onclick={() => oncontestar(null)}
    >{enBlancoTexto}</button
  >
{/snippet}

<!-- ADR-0011 -->
{#snippet ayuda()}{#if tapadas}Intenta recordarla antes de ver las opciones.{:else}Si la sabes, toca la respuesta{pc.current ? " o pulsa su número" : ""}.{/if}<br />Si no la sabes, toca «{enBlancoTexto}».{/snippet}

{#snippet rejilla()}
  <button
    class="flex shrink-0 cursor-pointer items-center justify-center gap-2 self-stretch rounded-[10px] border-2 border-linea bg-tarjeta px-3 py-2 text-[15px] font-semibold whitespace-nowrap text-texto"
    title="Las preguntas"
    onclick={() => (cuadricula = true)}
  >
    {@render icono(18, "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z")}
    {quedan === undefined || revision ? `${i + 1} / ${total}` : `Quedan ${quedan}`}
  </button>
{/snippet}

{#snippet icono(lado: number, d: string, grosor = 2)}
  <svg width={lado} height={lado} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={grosor} stroke-linecap="round" stroke-linejoin="round">
    <path {d} />
  </svg>
{/snippet}
