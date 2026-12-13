import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./index.css";

const rootEl = document.getElementById("root");
if (!rootEl) {
  throw new Error("Elemento raíz #root no encontrado.");
}

// El splash vive dentro de #root en el HTML; se reubica a <body> para que React
// no lo elimine al montar y pueda desvanecerse sobre la app ya renderizada.
const splash = document.getElementById("splash");
if (splash) {
  document.body.append(splash);
  splash.classList.add("splash-hide");
  splash.addEventListener(
    "transitionend",
    (event) => {
      if (event.target === splash) {
        splash.remove();
      }
    },
    { once: true }
  );
  window.setTimeout(() => splash.remove(), 600);
}

createRoot(rootEl).render(
  <StrictMode>
    <App />
  </StrictMode>
);
