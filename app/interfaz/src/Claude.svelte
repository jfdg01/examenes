<script lang="ts">
  let mensaje = $state("");
  let error = $state("");
  let copiado = $state("");
  const ayuda = "Ayúdame a abrir la pestaña Code de la app de Claude en mi ordenador, paso a paso. No sé programar.";

  async function crear() {
    error = "";
    copiado = "";
    const r = await fetch("api/llave", { method: "POST" }).catch(() => null);
    if (!r?.ok) {
      error = "No se pudo preparar el mensaje. Prueba otra vez.";
      return;
    }
    const llave = await r.json();
    const direccion = location.origin;
    mensaje = `Quiero que prepares mi materia en mi app de estudio, a partir de mis PDFs. No sé programar, así que hazlo tú todo.

La app trae las instrucciones para ti. Léelas con curl en ${direccion}/claude/guion y síguelas hasta el final.

Dirección: ${direccion}
Llave: ${llave}

La llave es mía. Solo abre esta materia, y caduca en 7 días.`;
  }

  async function copiar(texto: string, nombre: string) {
    error = "";
    await navigator.clipboard.writeText(texto).then(
      () => (copiado = nombre),
      () => (error = "No se pudo copiar. Selecciona el texto y cópialo a mano."),
    );
  }

  const boton = "cursor-pointer rounded-lg border-2 border-linea px-3 py-1.5 font-semibold";
</script>

<section class="claude my-3 rounded-xl bg-tarjeta p-3.5 text-[14px]">
  <div class="flex items-center gap-2.5">
    <b class="flex-1">Preguntas nuevas</b>
    <button class={boton} onclick={crear}>Crear con Claude</button>
  </div>
  {#if mensaje}
    <ol class="mt-2 list-decimal pl-5">
      <li>Sube tus PDFs aquí abajo.</li>
      <li>En tu ordenador, abre la app de Claude y entra en <b>Code</b>. Necesitas un plan de pago de Claude.</li>
      <li>Elige una carpeta vacía.</li>
      <li>Pega este mensaje y envíalo.</li>
    </ol>
    <textarea class="mt-2 w-full rounded-lg border-2 border-linea bg-transparent p-2 text-[13px]" rows="6" readonly aria-label="Mensaje para Claude" value={mensaje}></textarea>
    <div class="mt-2 flex flex-wrap gap-2.5">
      <button class={boton} onclick={() => copiar(mensaje, "mensaje")}>{copiado === "mensaje" ? "Copiado" : "Copiar mensaje"}</button>
      <button class={boton} onclick={() => copiar(ayuda, "ayuda")}>{copiado === "ayuda" ? "Pégalo en un chat de Claude" : "No encuentro Code"}</button>
    </div>
    <p class="mt-2 text-tenue">No compartas el mensaje: su llave deja cambiar esta materia durante 7 días.</p>
  {/if}
  {#if error}<p class="mt-2 text-aviso" role="alert">{error}</p>{/if}
</section>
