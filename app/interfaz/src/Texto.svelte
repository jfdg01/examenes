<script lang="ts">
  let { texto }: { texto: string } = $props();
  const partes = $derived(texto.split("```"));
  const codigo = (parte: string) => parte.slice(parte.indexOf("\n") + 1).trimEnd();
</script>

{#each partes as parte, k (k)}{#if k % 2}<code
      class="codigo my-2 block overflow-x-auto rounded-md border border-linea bg-fondo p-2.5 text-[12.5px]/[1.5] font-normal whitespace-pre text-texto pc:text-[14px]/[1.5]"
      >{codigo(parte)}</code
    >{:else}{parte}{/if}{/each}
