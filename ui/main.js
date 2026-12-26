const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);
const form = $("settings");
const logs = [];
let current = "stopped";

const LABELS = {
  stopped: ["Arrêté", "Le récepteur est éteint."],
  starting: ["Démarrage…", "Lancement de UxPlay."],
  waiting: ["En attente", "Sur l'iPhone : Centre de contrôle → Recopie de l'écran."],
  connected: ["Connecté", "Recopie en cours."],
  error: ["Erreur", "Voir le journal."],
};

function showStatus({ state, device, message }) {
  current = state;
  const [title, detail] = LABELS[state];
  $("status").dataset.state = state;
  $("state").textContent = title;
  $("detail").textContent = message ?? device ?? detail;
  $("toggle").textContent = ["stopped", "error"].includes(state) ? "Démarrer" : "Arrêter";
}

let pending = false;
function renderLogs() {
  if (pending) return;
  pending = true;
  requestAnimationFrame(() => {
    pending = false;
    const box = $("logs");
    const atBottom = box.scrollHeight - box.scrollTop - box.clientHeight < 20;
    box.textContent = logs.join("\n");
    if (atBottom) box.scrollTop = box.scrollHeight;
  });
}

async function checkSystem() {
  const report = await invoke("check_system");
  const warnings = [];
  if (!report.uxplay) warnings.push("uxplay.exe introuvable : lancer scripts\\build-uxplay.ps1.");
  if (report.uxplay && !report.firewall) {
    warnings.push("Le pare-feu n'autorise pas UxPlay sur ce réseau.");
    if (report.public_network) warnings.push("Réseau classé « Public » : le passer en « Privé » avant d'autoriser.");
  }
  $("warning-list").replaceChildren(
    ...warnings.map((text) => Object.assign(document.createElement("li"), { textContent: text })),
  );
  $("warnings").hidden = warnings.length === 0;
  $("firewall").hidden = !report.uxplay || report.firewall;
}

function fillForm(config) {
  for (const field of form.elements) {
    if (!field.name) continue;
    if (field.type === "checkbox") field.checked = config[field.name];
    else field.value = config[field.name];
  }
}

function readForm() {
  const config = {};
  for (const field of form.elements) {
    if (!field.name) continue;
    config[field.name] = field.type === "checkbox" ? field.checked : field.value;
  }
  config.fps = Number(config.fps);
  return config;
}

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  try {
    await invoke("save_config", { config: readForm() });
    $("saved").textContent = "Enregistré.";
    checkSystem();
  } catch (error) {
    $("saved").textContent = error;
  }
});
form.addEventListener("input", () => ($("saved").textContent = ""));

$("toggle").addEventListener("click", () => {
  const command = ["stopped", "error"].includes(current) ? "start_server" : "stop_server";
  invoke(command).catch(() => {}); // l'erreur arrive par l'événement « status »
});

$("firewall").addEventListener("click", async () => {
  try {
    await invoke("add_firewall_rule");
    await checkSystem();
  } catch (error) {
    $("saved").textContent = error;
  }
});

$("copy").addEventListener("click", async () => {
  await navigator.clipboard.writeText(logs.join("\n"));
  $("copy").textContent = "Copié";
  setTimeout(() => ($("copy").textContent = "Copier le journal"), 1500);
});

/* Mise à jour : vérifiée au lancement, puis toutes les six heures. */
const updateButton = $("update");
let update = { available: null };

async function checkUpdate() {
  update = await invoke("check_update");
  $("version").textContent = `Version ${update.current}`;
  updateButton.classList.toggle("ready", update.available !== null);
  updateButton.title = update.available
    ? `Installer la version ${update.available} et redémarrer`
    : "Vous avez la dernière version";
}

updateButton.addEventListener("click", async () => {
  updateButton.disabled = true;
  try {
    if (update.available) {
      updateButton.textContent = "Téléchargement…";
      await invoke("install_update");
    } else {
      await checkUpdate();
      if (!update.available) updateButton.textContent = "À jour";
    }
  } catch (error) {
    $("saved").textContent = error;
  }
  updateButton.disabled = false;
  setTimeout(() => (updateButton.textContent = "Mettre à jour"), 2000);
});

// Sans réseau, le bouton reste foncé ; un clic réessaie.
const silentCheck = () => checkUpdate().catch(() => {});
silentCheck();
setInterval(silentCheck, 6 * 3600 * 1000);

(async () => {
  await listen("status", ({ payload }) => showStatus(payload));
  await listen("log", ({ payload }) => {
    logs.push(payload);
    if (logs.length > 2000) logs.shift();
    renderLogs();
  });
  fillForm(await invoke("get_config"));
  showStatus(await invoke("get_status"));
  logs.splice(0, logs.length, ...(await invoke("get_logs")));
  renderLogs();
  await checkSystem();
})();
