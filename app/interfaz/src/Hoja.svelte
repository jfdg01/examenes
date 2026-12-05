<script lang="ts">
  import type { PreguntaDeSesion } from "./nucleo/nucleo.js";

  let { q, vuelve, onsiguiente, etiqueta }: { q: PreguntaDeSesion; vuelve: string | undefined; onsiguiente: () => void; etiqueta: string } = $props();
</script>

<div class="hoja pc:sticky pc:top-4 pc:max-h-[calc(100vh-32px)] pc:overflow-auto pc:[grid-area:hoja]">
  {#if vuelve === undefined}
    <p class="vacia hidden pc:my-[1em] pc:block pc:text-tenue">Elige una opción. La página sale aquí.</p>
  {:else}
    <p class="mt-3 mb-2 text-[13px] text-tenue">{q.concepto} · {vuelve}</p>
    {#if q.pagina}
      <img class="mb-3 hidden w-full rounded-lg bg-white pc:block" src={q.pagina.imagen} alt="La página {q.pagina.numero} de la fuente" />
    {/if}
    <div class="hidden gap-2 pc:flex">
      {#if q.pagina}
        <a
          class="flex items-center gap-1.5 rounded-xl border-2 border-linea bg-tarjeta px-4 text-[14px] whitespace-nowrap text-texto no-underline"
          href={q.pagina.pdf}
          target="_blank"
        >
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
            ><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6M8 13h8M8 17h8" /></svg
          >
          pág. {q.pagina.numero}
        </a>
      {/if}
      <button class="flex-1 cursor-pointer rounded-xl bg-acento p-4 text-[16px] font-semibold text-sobre-acento" onclick={onsiguiente}>{etiqueta}</button>
    </div>
  {/if}
</div>
