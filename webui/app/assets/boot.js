import init from "/webui.js";
init().catch(() => {
  document.getElementById("main").textContent = "Could not load the gateway console. Reload to try again.";
});
