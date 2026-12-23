<script lang="ts">
  import Fuera from "./Fuera.svelte";
  import type { Dia, Progreso } from "./nucleo/nucleo.js";

  let { progreso }: { progreso: Progreso } = $props();

  let elegido = $state(0);
  const mayor = $derived(Math.max(1, ...progreso.dias.map((d) => d.respuestas)));
  const total = $derived(progreso.dias.reduce((n, d) => n + d.respuestas, 0));
  const dia = $derived(progreso.dias.find((d) => d.hace === elegido));

  function fecha(hace: number): string {
    const d = new Date();
    d.setDate(d.getDate() - hace);
    return d.toLocaleDateString("es", { weekday: "short", day: "numeric", month: "short" });
  }
  const cuenta = (n: number, uno: string, varios: string) => `${n} ${n === 1 ? uno : varios}`;
  const texto = (d: Dia) =>
    `${d.hace ? fecha(d.hace) : "Hoy"}: ${cuenta(d.respuestas, "respuesta", "respuestas")}, ${cuenta(d.aciertos, "acierto", "aciertos")}`;
</script>

<section class="progreso my-3 rounded-xl bg-tarjeta p-3.5 text-[14px]">
  <div class="flex items-center gap-2.5">
    <b class="flex-1">Progreso</b>
    <span class="text-[13px] text-tenue tabular-nums">{total} de test en {progreso.dias.length} días</span>
  </div>
  <div class="mt-3 flex h-24 border-b border-tenue">
    {#each progreso.dias as d (d.hace)}
      <button
        class={["dia flex min-w-0 flex-1 cursor-pointer flex-col items-center justify-end px-px", elegido === d.hace && "bg-linea"]}
        aria-label={texto(d)}
        aria-pressed={elegido === d.hace}
        onclick={() => (elegido = d.hace)}
        onpointerenter={() => (elegido = d.hace)}
      >
        {#if d.respuestas}
          <span class="flex w-full max-w-6 flex-col gap-0.5 overflow-hidden rounded-t" style:height="{(100 * d.respuestas) / mayor}%">
            {#if d.respuestas > d.aciertos}<i class="bg-tenue" style:flex={d.respuestas - d.aciertos}></i>{/if}
            {#if d.aciertos}<i class="bg-acierto" style:flex={d.aciertos}></i>{/if}
          </span>
        {/if}
      </button>
    {/each}
  </div>
  <p class="mt-1 flex justify-between text-[12px] text-tenue"><span>{fecha(progreso.dias.length - 1)}</span><span>Hoy</span></p>
  <p class="mt-1.5 flex flex-wrap gap-x-2.5 text-[13px] text-tenue">
    <span><i class="mr-1 inline-block size-2 rounded-full bg-acierto"></i>aciertos</span>
    <span><i class="mr-1 inline-block size-2 rounded-full bg-tenue"></i>fallos y en blanco</span>
  </p>
  {#if dia}<p class="del-dia mt-1.5 text-[13px] tabular-nums">{texto(dia)}</p>{/if}
  {#if progreso.flojos.length}
    <b class="mt-3.5 block">Conceptos flojos</b>
    {#each progreso.flojos as c, k (k)}
      <p class="flojo mt-2">
        {c.idea}
        <span class="block text-[13px] text-tenue">
          {c.aciertos} de {c.respuestas} últimas respuestas acertadas · <Fuera href={c.pagina.pdf}>{c.pagina.fuente}</Fuera>
        </span>
      </p>
    {/each}
  {/if}
</section>
