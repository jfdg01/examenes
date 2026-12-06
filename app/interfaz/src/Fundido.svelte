<script lang="ts">
  let { src, alt }: { src: string; alt: string } = $props();
  let lista = $state(false);

  function fundir(img: HTMLImageElement) {
    let viva = true;
    lista = false;
    img.decode().catch(() => {}).then(() => viva && (lista = true));
    return () => (viva = false);
  }
</script>

{#key src}
  <img class={["block w-full transition-opacity duration-300", lista ? "opacity-100" : "opacity-0"]} {src} {alt} {@attach fundir} />
{/key}
