// Talks to the self-update plugin through window.__TAURI__ (withGlobalTauri).
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const statusText = document.getElementById("status");
const applyButton = document.getElementById("apply");

function show(status) {
  if (!status) {
    statusText.textContent = "This build has no updater.";
    return;
  }
  const state = status.state;
  statusText.textContent = `${state.type}${state.version ? " " + state.version : ""}`;
  applyButton.hidden = state.type !== "ready";
}

function send(command) {
  return invoke("plugin:self-update|command", { command });
}

document.getElementById("check").addEventListener("click", () => send({ type: "check_now" }));
applyButton.addEventListener("click", () => send({ type: "apply_update" }));

listen("self-update://status", (event) => show(event.payload));
invoke("plugin:self-update|get_status").then(show);
