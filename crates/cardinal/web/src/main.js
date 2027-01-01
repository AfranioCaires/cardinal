import init from "../pkg/cardinal.js";

const status = document.getElementById("loading");
const portuguese = (navigator.language || "").toLowerCase().startsWith("pt");
status.textContent = portuguese ? "Carregando o Cardinal…" : "Loading Cardinal…";

// The embedded editor (?host=1) lives inside someone else's page and must not install itself.
if ("serviceWorker" in navigator && !location.search.includes("host=1") && import.meta.env.PROD) {
  navigator.serviceWorker.register("./sw.js").catch((error) => console.error(error));
}

// Builds that carry the HTML phone app (cardinal-next) send phones to it, by the rule of `phone::wanted` in the app.
function phoneWanted() {
  const ui = new URLSearchParams(location.search).get("ui");
  if (ui) return ui === "phone";
  const short = Math.min(innerWidth, innerHeight);
  return matchMedia("(pointer: coarse)").matches && short > 0 && short < 600;
}

if (import.meta.env.VITE_PHONE_WEB === "1" && !location.search.includes("host=1") && phoneWanted()) {
  location.replace("./phone/");
} else {
  start();
}

function start() {
  init().catch((e) => {
    if (String(e).includes("Using exceptions for control flow")) return;
    status.textContent = (portuguese ? "Não foi possível iniciar: " : "Could not start: ") + e;
    console.error(e);
  });
}
