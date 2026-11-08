import init from "../pkg/cardinal.js";

const status = document.getElementById("loading");

init().catch((e) => {
  // GPUI throws a control-flow exception once its event loop is running.
  if (String(e).includes("Using exceptions for control flow")) return;
  status.textContent = "Não foi possível iniciar: " + e;
  console.error(e);
});
