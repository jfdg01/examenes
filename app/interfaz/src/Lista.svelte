<script lang="ts">
  import Pomodoro from "./Pomodoro.svelte";
  import { cuandoEsElExamen } from "./examen";
  import type { MateriaDeLaLista } from "./nucleo/nucleo.js";

  let materias = $state.raw<MateriaDeLaLista[] | null>(null);
  let error = $state("");
  fetch("/api/materias")
    .then((r) => (r.ok ? r.json() : Promise.reject(new Error(`El servidor responde ${r.status}`))))
    .then((lista) => (materias = lista))
    .catch((e) => (error = e.message));
</script>

<main class="mx-auto max-w-[560px] p-4">
  <p class="flex items-center justify-end text-[13px] text-tenue"><Pomodoro /></p>
  <h1 class="mt-2 mb-1 text-[24px] font-bold">Materias</h1>
  {#if materias?.length === 0}
    <p class="my-3 rounded-xl bg-tarjeta p-3.5">No hay materias</p>
  {/if}
  {#each materias ?? [] as m (m.carpeta)}
    <a class="materia my-3 block rounded-xl bg-tarjeta p-4" href="/{m.carpeta}/">
      <b class="block text-[16px] font-semibold">{m.titulo}</b>
      <span class="flex flex-wrap gap-x-2.5 text-[13px] text-tenue">
        {#if m.vencidas}<span class="text-aviso">{m.vencidas === 1 ? "1 vencida" : `${m.vencidas} vencidas`}</span>{/if}
        {#if m.faltan != null}<span>{cuandoEsElExamen(m.faltan)}</span>{/if}
      </span>
    </a>
  {/each}
  {#if error}<p class="my-3 text-aviso">{error}</p>{/if}
</main>
