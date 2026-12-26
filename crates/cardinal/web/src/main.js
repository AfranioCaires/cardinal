import init from "../pkg/cardinal.js";

const status = document.getElementById("loading");
const portuguese = (navigator.language || "").toLowerCase().startsWith("pt");
status.textContent = portuguese ? "Carregando o Cardinal…" : "Loading Cardinal…";

// The embedded editor (?host=1) lives inside someone else's page and must not install itself.
if ("serviceWorker" in navigator && !location.search.includes("host=1") && import.meta.env.PROD) {
  navigator.serviceWorker.register("./sw.js").catch((error) => console.error(error));
}

init().catch((e) => {
  if (String(e).includes("Using exceptions for control flow")) return;
  status.textContent = (portuguese ? "Não foi possível iniciar: " : "Could not start: ") + e;
  console.error(e);
});
