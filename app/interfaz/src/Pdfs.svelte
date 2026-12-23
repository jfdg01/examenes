<script lang="ts">
  import Fuera from "./Fuera.svelte";
  import type { EstadoDelPdf, PdfSuelto } from "./nucleo/nucleo.js";

  const TROZO = 20 * 2 ** 20;

  let sueltos = $state.raw<PdfSuelto[]>([]);
  let subiendo = $state("");
  let errores = $state.raw<string[]>([]);
  let reloj: ReturnType<typeof setTimeout> | undefined;

  async function mirar() {
    clearTimeout(reloj);
    const r = await fetch("api/pdfs").catch(() => null);
    if (r?.ok) sueltos = await r.json();
    if (!r?.ok || sueltos.some((s) => s.estado.tipo === "Procesando")) reloj = setTimeout(mirar, 2000);
  }
  $effect(() => {
    mirar();
    return () => clearTimeout(reloj);
  });

  async function subir(archivo: File) {
    const nombre = archivo.name.toLowerCase().endsWith(".pdf") ? archivo.name.slice(0, -4) + ".pdf" : archivo.name;
    let desde = 0;
    do {
      subiendo = `Subiendo ${archivo.name}: ${Math.floor((100 * desde) / archivo.size)} %. No cierres esta página.`;
      const trozo = archivo.slice(desde, desde + TROZO);
      const r = await fetch(`pdfs/${encodeURIComponent(nombre)}?desde=${desde}&total=${archivo.size}`, { method: "PUT", body: trozo });
      if (!r.ok) throw new Error((await r.text()) || `El servidor responde ${r.status}`);
      desde += TROZO;
    } while (desde < archivo.size);
  }

  async function elegir(e: Event & { currentTarget: HTMLInputElement }) {
    const entrada = e.currentTarget;
    const archivos = [...(entrada.files ?? [])];
    entrada.value = "";
    errores = [];
    for (const archivo of archivos) {
      await subir(archivo).catch((e) => (errores = [...errores, `${archivo.name}: ${e instanceof TypeError ? "se cortó la red" : e.message}`]));
      await mirar();
    }
    subiendo = "";
  }

  function texto(estado: EstadoDelPdf): string {
    if (estado.tipo === "Procesando") return `Procesando el PDF: ${estado.hechas} de ${estado.paginas} páginas`;
    return estado.tipo === "Fallo" ? "No se pudo procesar el PDF. Súbelo otra vez" : "Listo. Pide a Claude que lo añada al temario";
  }
</script>

<section class="pdfs my-3 rounded-xl bg-tarjeta p-3.5 text-[14px]">
  <div class="flex items-center gap-2.5">
    <b class="flex-1">PDFs nuevos</b>
    <label
      class={[
        "rounded-lg border-2 border-linea px-3 py-1.5 font-semibold focus-within:outline-2 focus-within:outline-acento",
        subiendo ? "opacity-50" : "cursor-pointer",
      ]}
    >
      Subir PDF
      <input class="sr-only" type="file" accept="application/pdf,.pdf" multiple disabled={!!subiendo} onchange={elegir} />
    </label>
  </div>
  {#if subiendo}<p class="mt-2 text-tenue" aria-live="polite">{subiendo}</p>{/if}
  {#each errores as error (error)}<p class="mt-2 text-aviso">{error}</p>{/each}
  {#each sueltos as s (s.nombre)}
    <p class="suelto mt-2">
      {#if s.estado.tipo === "Listo"}<Fuera href="pdfs/{s.nombre}">{s.nombre}</Fuera>{:else}{s.nombre}{/if}
      <span class={["block text-[13px]", s.estado.tipo === "Fallo" ? "text-aviso" : "text-tenue"]}>{texto(s.estado)}</span>
    </p>
  {/each}
</section>
