<script lang="ts" module>
  // ADR-0012
  let audio: AudioContext | undefined;
  // ADR-0012
  addEventListener("click", () => (audio = new AudioContext()), { once: true, capture: true });
</script>

<script lang="ts">
  type Fase = "estudio" | "pausa" | "larga";
  type Estado = { fase: Fase; hechos: number; dia: string; fin: number | null; resta: number };
  const MIN = 60_000;
  const ESPERA_SIN_AUDIO = 2_000;
  const duracion: Record<Fase, number> = { estudio: 25 * MIN, pausa: 5 * MIN, larga: 20 * MIN };
  const clave = "pomodoro";
  const diaDe = (ms: number) => new Date(ms).toDateString();
  const leer = (): Estado | null => JSON.parse(localStorage.getItem(clave) ?? "null");

  let ahora = $state(Date.now());
  let e = $state.raw<Estado>(leer() ?? { fase: "estudio", hechos: 0, dia: diaDe(Date.now()), fin: null, resta: duracion.estudio });
  let abierto = $state(false);
  let raiz: HTMLElement;
  const hechos = $derived(e.dia === diaDe(ahora) ? e.hechos : 0);
  const resta = $derived(e.fin ? Math.max(0, e.fin - ahora) : e.resta);
  const segundos = $derived(Math.ceil(resta / 1000));
  const tiempo = $derived(`${Math.floor(segundos / 60)}:${String(segundos % 60).padStart(2, "0")}`);
  const hecho = $derived(1 - resta / Math.max(duracion[e.fase], resta));
  const empezada = $derived(!!e.fin || e.resta !== duracion[e.fase]);
  const corre = $derived(!!e.fin);
  const fase = $derived({ estudio: "Estudio", pausa: "Pausa", larga: "Pausa larga" }[e.fase]);

  const guardar = (cambio: Partial<Estado>) => localStorage.setItem(clave, JSON.stringify((e = { ...e, hechos, dia: diaDe(ahora), ...cambio })));

  $effect(() => {
    const reloj = new Worker(new URL("./reloj.ts", import.meta.url), { type: "module" });
    reloj.onmessage = () => {
      ahora = Date.now();
      if (!e.fin || e.fin + (audio?.state === "running" ? 0 : ESPERA_SIN_AUDIO) > ahora) return;
      const guardado = leer();
      if (guardado && guardado.fin !== e.fin) return (e = guardado);
      sonar();
      const acaba = fase;
      saltar();
      notificar(`Fin: ${acaba}`, `Sigue: ${fase}`);
    };
    const seguir = (ev: StorageEvent) => ev.key === clave && ev.newValue && (e = JSON.parse(ev.newValue));
    addEventListener("storage", seguir);
    return () => {
      reloj.terminate();
      removeEventListener("storage", seguir);
    };
  });

  $effect(() => {
    if (!corre) return;
    const titulo = document.title;
    $effect(() => {
      document.title = `${tiempo} · ${fase}`;
    });
    return () => (document.title = titulo);
  });

  function saltar() {
    const cuenta = e.fase === "estudio" ? hechos + 1 : hechos;
    const sigue: Fase = e.fase !== "estudio" ? "estudio" : cuenta % 3 ? "pausa" : "larga";
    guardar({ fase: sigue, hechos: cuenta, fin: null, resta: duracion[sigue] });
  }

  const volver = () => guardar({ fase: "estudio", hechos: 0, fin: null, resta: duracion.estudio });

  function reiniciar() {
    ahora = Date.now();
    guardar({ fin: e.fin && ahora + duracion[e.fase], resta: duracion[e.fase] });
  }

  function alternar() {
    ahora = Date.now();
    if (e.fin) return guardar({ fin: null, resta: Math.max(0, e.fin - ahora) });
    guardar({ fin: ahora + e.resta });
    if ("Notification" in window && Notification.permission === "default") Notification.requestPermission();
  }

  const mas5 = () => guardar(e.fin ? { fin: e.fin + 5 * MIN } : { resta: e.resta + 5 * MIN });

  function notificar(titulo: string, body: string) {
    if (!("Notification" in window) || Notification.permission !== "granted") return;
    try {
      new Notification(titulo, { body });
    } catch {
      return;
    }
  }

  function sonar() {
    if (!audio) return;
    [660, 880, 660].forEach((f, k) => {
      const t = audio!.currentTime + k * 0.4;
      const o = audio!.createOscillator();
      const g = audio!.createGain();
      o.frequency.value = f;
      g.gain.setValueAtTime(0, t);
      g.gain.linearRampToValueAtTime(0.15, t + 0.05);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.38);
      o.connect(g).connect(audio!.destination);
      o.start(t);
      o.stop(t + 0.4);
    });
  }
</script>

<svelte:window
  onclick={(ev) => !raiz.contains(ev.target as Node) && (abierto = false)}
  onkeydown={(ev) => ev.key === "Escape" && (abierto = false)}
/>

<span
  bind:this={raiz}
  class="pomodoro relative inline-flex h-7 shrink-0 items-center rounded-md border border-linea bg-tarjeta text-[12px] font-semibold"
  class:text-aviso={e.fase === "estudio"}
  class:text-acierto={e.fase !== "estudio"}
>
  <button class="flex h-full cursor-pointer items-center gap-1 pl-2 tabular-nums" title={e.fin ? "Pausar" : empezada ? "Seguir" : "Empezar"} onclick={alternar}>
    {#if e.fin}{@render icono(9, "M8 5v14M16 5v14")}{:else}{@render icono(9, "M6 4l14 8-14 8z", true)}{/if}
    {tiempo}
  </button>
  <button class="flex h-full cursor-pointer items-center px-1.5 text-tenue hover:text-texto focus:text-texto" title="Los controles" aria-expanded={abierto} onclick={() => (abierto = !abierto)}>
    {@render icono(12, "M6 9l6 6 6-6")}
  </button>
  <span class="pointer-events-none absolute inset-x-1.5 bottom-0 h-px">
    <span class="block h-full bg-current opacity-60" style:width="{hecho * 100}%"></span>
  </span>
  <span class="absolute top-full right-0 z-30 pt-1" hidden={!abierto}>
    <span class="flex flex-col gap-1 rounded-lg border border-linea bg-tarjeta p-1.5 text-texto shadow-lg">
      <span class="px-1 text-[11px] font-normal whitespace-nowrap text-tenue">{e.fase === "estudio" ? `Estudio · ${(hechos % 3) + 1} de 3` : fase}</span>
      <span class="flex gap-1 [&>button]:flex [&>button]:h-7 [&>button]:flex-1 [&>button]:cursor-pointer [&>button]:items-center [&>button]:justify-center [&>button]:rounded-md [&>button]:px-2 [&>button]:hover:bg-linea">
        <button title={e.fin ? "Pausar" : empezada ? "Seguir" : "Empezar"} onclick={alternar}>
          {#if e.fin}{@render icono(14, "M8 5v14M16 5v14")}{:else}{@render icono(14, "M6 4l14 8-14 8z", true)}{/if}
        </button>
        <button title="+5 min" onclick={mas5}>+5</button>
        <button title={e.fase === "estudio" ? "Saltar el estudio" : "Saltar la pausa"} onclick={saltar}>{@render icono(14, "M5 4l10 8-10 8zM19 5v14")}</button>
        <button title="Reiniciar la fase" onclick={reiniciar}>{@render icono(14, "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5")}</button>
        <button title="Volver al estudio 1" onclick={volver}>{@render icono(14, "M19 4L9 12l10 8zM5 5v14")}</button>
      </span>
    </span>
  </span>
</span>

{#snippet icono(lado: number, d: string, relleno = false)}
  <svg width={lado} height={lado} viewBox="0 0 24 24" fill={relleno ? "currentColor" : "none"} stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
    <path {d} />
  </svg>
{/snippet}
