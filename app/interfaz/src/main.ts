import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import Lista from "./Lista.svelte";
import cargarNucleo from "./nucleo/nucleo.js";

const pantalla = location.pathname !== "/" ? App : Lista;
cargarNucleo().then(() => mount(pantalla, { target: document.getElementById("app")! }));
// ADR-0002
if (import.meta.env.PROD) navigator.serviceWorker?.register("/sw.js").catch(() => {});
