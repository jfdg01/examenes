<script lang="ts">
  import Fuera from "./Fuera.svelte";
  import Pdfs from "./Pdfs.svelte";
  import Pomodoro from "./Pomodoro.svelte";
  import Progreso from "./Progreso.svelte";
  import { cuandoEsElExamen } from "./examen";
  import type { CifraDeDesarrollo, Inicio, Par, Progreso as DatosDelProgreso, TemaDelInicio } from "./nucleo/nucleo.js";

  let { inicio, progreso, desarrollo, objetivo, error, onobjetivo, onempezar, ondesarrollo, onseleccion }: {
    inicio: Inicio | null;
    progreso: DatosDelProgreso | null;
    desarrollo: CifraDeDesarrollo | undefined;
    objetivo: number;
    error: string;
    onobjetivo: (objetivo: number) => void;
    onempezar: (tipo: "sesion" | "simulacro" | "repaso") => void;
    ondesarrollo: () => void;
    onseleccion: (seleccion: Par[]) => void;
  } = $props();

  function marcar(temas: TemaDelInicio[], t: TemaDelInicio, apartados: string[], marcado: boolean) {
    onseleccion(
      temas.flatMap((u) =>
        u.apartados
          .filter((a) => (u.pdf === t.pdf && apartados.includes(a.apartado) ? marcado : a.marcado))
          .map((a) => ({ pdf: u.pdf, apartado: a.apartado })),
      ),
    );
  }

  const clavePlegados = "temas-plegados";
  let plegados = $state(localStorage.getItem(clavePlegados) === "si");
  function plegar() {
    plegados = !plegados;
    localStorage.setItem(clavePlegados, plegados ? "si" : "no");
  }
  let abiertos = $state<string[]>([]);
  const abrir = (pdf: string) => (abiertos = abiertos.includes(pdf) ? abiertos.filter((p) => p !== pdf) : [...abiertos, pdf]);

  function deDesarrollo(pdf: string, apartados: string[]): string {
    const pares = desarrollo?.pares.filter((p) => p.pdf === pdf && apartados.includes(p.apartado)) ?? [];
    const hay = pares.reduce((n, p) => n + p.hay, 0);
    return hay ? ` · ${pares.reduce((n, p) => n + p.sabes, 0)}/${hay} desarrollo` : "";
  }
</script>

<main class="flex h-dvh flex-col">
  <div class="min-h-0 flex-1 overflow-auto">
    <div class="mx-auto max-w-[560px] p-4">
      <p class="flex items-center gap-3 text-[13px] text-tenue"><a class="volver mr-auto" href="/">← Materias</a><Pomodoro /></p>
      {#if inicio}
        <h1 class="mt-2 mb-1 text-[24px] font-bold">{inicio.titulo}</h1>
        {#if inicio.estado === "BancoVacio"}
          <section class="my-3 rounded-xl bg-tarjeta p-3.5">
            <p>El banco no tiene preguntas</p>
            {#if inicio.temas.length}
              <p class="mt-3 text-[14px] font-bold">PDFs del temario</p>
              <ul class="text-[14px]">
                {#each inicio.temas as tema (tema.pdf)}
                  <li class="pdf-del-temario flex items-center gap-2.5 py-1.5">
                    <span class="min-w-0 flex-1 font-semibold">{tema.nombre.replace(". ", ".\u00a0")}</span>
                    <Fuera clase="text-[13px]" href="pdfs/{tema.pdf}">PDF</Fuera>
                  </li>
                {/each}
              </ul>
            {/if}
          </section>
        {:else}
          {@const t = inicio.tarjeta}
          <div class="mt-3.5 flex h-5 overflow-hidden rounded-md">
            <i class="bg-acierto" style:flex={t.sabes}></i>
            <i class="bg-aviso" style:flex={t.no_sabes}></i>
            <i class="bg-linea" style:flex={t.sin_ver}></i>
          </div>
          <dl class="mt-1.5 grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-[13px] text-tenue">
            <dt class="font-semibold text-texto">Test</dt>
            <dd class="flex flex-wrap gap-x-2.5">
              <span><i class="mr-1 inline-block size-2 rounded-full bg-acierto"></i>{t.sabes} sabes</span>
              <span><i class="mr-1 inline-block size-2 rounded-full bg-aviso"></i>{t.no_sabes} no sabes</span>
              <span><i class="mr-1 inline-block size-2 rounded-full bg-linea"></i>{t.sin_ver} sin ver</span>
              <span>(de {t.sabes + t.no_sabes + t.sin_ver})</span>
            </dd>
            {#if desarrollo?.hay}
              <dt class="font-semibold text-texto">Desarrollo</dt>
              <dd class="cifra-desarrollo">{desarrollo.sabes} sabes (de {desarrollo.hay})</dd>
            {/if}
          </dl>
          {#if inicio.parte}<p class="mt-1 text-[13px] text-aviso">{inicio.parte}. Puedes cambiar la selección abajo.</p>{/if}
          {#if t.pronostico}
            {@const p = t.pronostico}
            <div class="my-3 rounded-xl bg-tarjeta p-3.5">
              <label class="flex items-center gap-3">
                <b class="text-[16px] whitespace-nowrap">Sacar más de <span class="inline-block w-[3ch] tabular-nums">{objetivo.toLocaleString("es")}</span></b>
                <input
                  class="min-w-0 flex-1 accent-acento"
                  type="range"
                  min="0.5"
                  max="10"
                  step="0.5"
                  value={objetivo}
                  oninput={(e) => onobjetivo(Number(e.currentTarget.value))}
                />
              </label>
              <div class="hitos mt-3.5 flex justify-between gap-2.5 text-center">
                {@render cifra("Hoy", p.hoy, t.sabes)}
                {#each p.hitos as h (h.sesiones)}{@render cifra(`+${h.sesiones} sesiones`, h.probabilidad, h.sabes)}{/each}
              </div>
              {#if p.faltan !== undefined}
                <p class="mt-3 text-[13px] text-tenue">{cuandoEsElExamen(p.faltan)}</p>
              {/if}
            </div>
          {/if}
          {@const enteros = inicio.temas.filter((u) => u.apartados.every((a) => a.marcado)).length}
          <fieldset class="my-3 rounded-xl bg-tarjeta p-3.5 text-[14px]">
            <button class="plegar-temas flex w-full cursor-pointer items-center gap-2.5 text-left" aria-expanded={!plegados} onclick={plegar}>
              <b class="flex-1">Temas</b>
              <span class="text-[13px] text-tenue tabular-nums">{enteros} de {inicio.temas.length} marcados</span>
              {@render flecha(!plegados)}
            </button>
            {#each plegados ? [] : inicio.temas as tema (tema.pdf)}
              {@const marcados = tema.apartados.filter((a) => a.marcado).length}
              <label class="tema flex items-center gap-2.5 py-1.5">
                <input
                  class="size-4 accent-acento"
                  type="checkbox"
                  checked={marcados === tema.apartados.length}
                  indeterminate={marcados > 0 && marcados < tema.apartados.length}
                  onchange={(e) => marcar(inicio.temas, tema, tema.apartados.map((a) => a.apartado), e.currentTarget.checked)}
                />
                <span class="min-w-0 flex-1">
                  <span class="block font-semibold">{tema.nombre.replace(". ", ".\u00a0")}</span>
                  <span class="block text-[13px] text-tenue tabular-nums">{tema.sabes}/{tema.preguntas} preguntas{deDesarrollo(
                      tema.pdf,
                      tema.apartados.map((a) => a.apartado),
                    )}</span>
                </span>
                <Fuera clase="self-center text-[13px]" href="pdfs/{tema.pdf}">PDF</Fuera>
                {#if tema.apartados.length > 1}
                  <button
                    class="abrir-tema cursor-pointer self-start"
                    title="Apartados"
                    aria-expanded={abiertos.includes(tema.pdf)}
                    onclick={(e) => {
                      e.preventDefault();
                      abrir(tema.pdf);
                    }}>{@render flecha(abiertos.includes(tema.pdf))}</button
                  >
                {/if}
              </label>
              {#if tema.apartados.length > 1 && abiertos.includes(tema.pdf)}
                {#each tema.apartados as a (a.apartado)}
                  <label class="apartado ml-6.5 flex items-center gap-2.5 py-0.5 text-tenue">
                    <input
                      class="size-4 accent-acento"
                      type="checkbox"
                      checked={a.marcado}
                      onchange={(e) => marcar(inicio.temas, tema, [a.apartado], e.currentTarget.checked)}
                    />
                    <span class="min-w-0 flex-1">
                      <span class="block">{a.nombre}</span>
                      <span class="block text-[13px] tabular-nums">{a.sabes}/{a.preguntas} preguntas{deDesarrollo(tema.pdf, [a.apartado])}</span>
                    </span>
                  </label>
                {/each}
              {/if}
            {/each}
          </fieldset>
          {#if progreso?.dias.some((d) => d.respuestas) || progreso?.flojos.length}<Progreso {progreso} />{/if}
        {/if}
        <Pdfs />
      {/if}
      {#if error}<p class="my-3 text-aviso">{error}</p>{/if}
    </div>
  </div>
  {#if inicio && inicio.estado !== "BancoVacio"}
    <div class="pie mx-auto flex w-full max-w-[560px] flex-col gap-2.5 px-4 pt-3 pb-[calc(12px+env(safe-area-inset-bottom))]">
      {#if desarrollo?.sin_corregir}
        <p class="sin-corregir m-0 text-[13px] text-aviso">
          {desarrollo.sin_corregir === 1 ? "1 respuesta sin corregir" : `${desarrollo.sin_corregir} respuestas sin corregir`}
        </p>
      {/if}
      <div class="flex gap-2.5">
        <button
          class="flex-1 cursor-pointer rounded-xl bg-acento p-4 text-[16px] font-semibold text-sobre-acento disabled:cursor-default disabled:opacity-50"
          disabled={inicio.sesion === 0}
          onclick={() => onempezar("sesion")}>Tipo test ({inicio.sesion})</button
        >
        {#if desarrollo}
          <button
            class="desarrollo flex-1 cursor-pointer rounded-xl bg-acento p-4 text-[16px] font-semibold text-sobre-acento disabled:cursor-default disabled:opacity-50"
            disabled={desarrollo.sesion === 0}
            onclick={ondesarrollo}>Desarrollo ({desarrollo.sesion})</button
          >
        {/if}
      </div>
      {#if inicio.falladas}
        <button
          class="block w-full cursor-pointer rounded-xl border-2 border-linea bg-tarjeta p-4 text-[16px] font-semibold"
          onclick={() => onempezar("repaso")}>Repasar falladas ({inicio.falladas})</button
        >
      {/if}
      {#if inicio.simulacro !== undefined}
        <button
          class="block w-full cursor-pointer rounded-xl border-2 border-linea bg-tarjeta p-4 text-[16px] font-semibold disabled:cursor-default disabled:opacity-50"
          disabled={inicio.simulacro === 0}
          onclick={() => onempezar("simulacro")}
          >Simulacro ({#if desarrollo?.simulacro}{desarrollo.simulacro} de desarrollo y {inicio.simulacro} de test{:else}{inicio.simulacro} preguntas{/if})</button
        >
      {/if}
    </div>
  {/if}
</main>

{#snippet flecha(abierta: boolean)}
  <i class={["block w-4 text-center text-tenue not-italic transition-transform", abierta && "rotate-90"]}>›</i>
{/snippet}

{#snippet cifra(cuando: string, probabilidad: number, n: number)}
  <div>
    <span class="text-[13px] font-semibold whitespace-nowrap">{cuando}</span>
    <b class="block text-[26px]/[1.1] text-acento">{probabilidad} %</b>
    <span class="text-[12px] text-tenue">sabes {n}</span>
  </div>
{/snippet}
