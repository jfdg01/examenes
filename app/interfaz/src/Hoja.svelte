<script lang="ts">
  import type { PreguntaDeSesion } from "./nucleo/nucleo.js";
  import Fundido from "./Fundido.svelte";

  let { q, vuelve, onsiguiente, etiqueta }: { q: PreguntaDeSesion; vuelve: string | undefined; onsiguiente: () => void; etiqueta: string } = $props();

  $effect(() => {
    if (!q.pagina) return;
    const previa = new Image();
    previa.src = q.pagina.imagen;
    previa.decode().catch(() => {});
  });
</script>

<div class="hoja pc:-mx-5 pc:px-5 pc:sticky pc:top-4 pc:max-h-[calc(100vh-32px)] pc:overflow-auto pc:[grid-area:hoja]">
  {#if vuelve === undefined}
    <p class="vacia hidden pc:my-[1em] pc:block pc:text-tenue">Elige una opción. La página sale aquí.</p>
  {:else}
    <p class="mt-3 mb-2 text-[13px] text-tenue pc:text-center">{q.concepto} · {vuelve}</p>
    {#if q.pagina}
      <div class="mb-3 hidden pc:-mx-5 pc:block pc:w-[calc(100%+40px)] pc:max-w-none">
        <Fundido src={q.pagina.imagen} alt="La página {q.pagina.numero} de la fuente" />
      </div>
    {/if}
    <div class="hidden gap-2 pc:flex">
      {#if q.pagina}
        <a
          class="flex items-center gap-1.5 rounded-xl border-2 border-linea bg-tarjeta px-4 text-[14px] whitespace-nowrap text-texto no-underline"
          href={q.pagina.pdf}
          target="_blank"
        >
          Abrir PDF
          <svg width="14" height="14" viewBox="1.7 1.7 20.6 20.6" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"
            ><path d="M21 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h6M21 3l-9 9M15 3h6v6" /></svg
          >
        </a>
      {/if}
      <button class="flex-1 cursor-pointer rounded-xl bg-acento p-4 text-[16px] font-semibold text-sobre-acento" onclick={onsiguiente}>{etiqueta}</button>
    </div>
  {/if}
</div>
