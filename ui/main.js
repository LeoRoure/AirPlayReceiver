const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);
const form = $("settings");
const logs = [];
let current = "stopped";

/* Pour chaque état : le mot, le titre qui dit quoi faire, et la phrase. */
const LABELS = {
  stopped: ["Arrêté", "Prêt à démarrer", "Démarrez le récepteur, puis prenez votre iPhone."],
  starting: ["Démarrage", "Un instant…", "Le récepteur se lance."],
  waiting: ["En attente", "Prenez votre iPhone", "Centre de contrôle, puis Recopie de l’écran, puis « {nom} »."],
  connected: ["Connecté", "Recopie en cours", "L’écran s’affiche dans la fenêtre vidéo. Alt+Entrée pour le plein écran."],
  error: ["Erreur", "Le récepteur s’est arrêté", "Ouvrez le journal pour voir la cause, puis redémarrez."],
};
const isOff = () => ["stopped", "error"].includes(current);

/* Trois vues : l'accueil, et le journal ou les réglages avec un retour (ou Échap). */
const VIEWS = { home: "home", journal: "journal", settings: "settings-view" };
function show(view) {
  for (const [name, id] of Object.entries(VIEWS)) $(id).hidden = name !== view;
  for (const button of document.querySelectorAll("header [data-view]")) {
    if (button.dataset.view === view) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  }
  if (view === "journal") renderLogs();
}
for (const button of document.querySelectorAll("[data-view]")) {
  button.addEventListener("click", () => show(button.dataset.view));
}
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !$("palette").open) show("home");
});

/* Durée de la session, comptée seulement si la connexion a eu lieu sous nos yeux. */
let since = null;
let clock = null;
function sessionClock() {
  const seconds = Math.floor((Date.now() - since) / 1000);
  const two = (n) => String(n).padStart(2, "0");
  $("airplay-meta").textContent = ` · ${two(Math.floor(seconds / 60))}:${two(seconds % 60)}`;
}

function showStatus({ state, device, message, pin }) {
  const connecting = state === "connected" && current !== "connected";
  current = state;
  let [word, title, detail] = LABELS[state];
  detail = detail.replace("{nom}", () => saved?.name ?? "ce PC");
  if (state === "connected" && device) title = device;
  if (pin) [title, detail] = ["Tapez ce code", "Sur l’iPhone, quand il le demande."];
  document.body.dataset.state = state;
  $("status-word").textContent = word;
  $("state").textContent = title;
  $("detail").textContent = message ?? detail;
  $("toggle").textContent = isOff() ? "Démarrer" : "Arrêter";
  $("toggle").classList.toggle("primary", isOff());

  $("pin").hidden = !pin;
  $("pin-code").replaceChildren(...[...(pin ?? "")].map((digit) => Object.assign(document.createElement("span"), { textContent: digit })));
  if (pin) show("home");

  if (connecting) {
    since = Date.now();
    clock = setInterval(sessionClock, 1000);
    sessionClock();
  } else if (state !== "connected") {
    clearInterval(clock);
    $("airplay-meta").textContent = "";
  }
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

/* Réglages. */
let saved = null;

/* Le nom et la qualité en vigueur, au pied de l'accueil. */
function showSummary(config) {
  $("airplay-name").textContent = config.name;
  const resolution = form.elements.resolution.querySelector(`[value="${config.resolution}"]`)?.text ?? config.resolution;
  $("quality").textContent = `${resolution} · ${config.fps} images/s`;
}

async function checkSystem() {
  const report = await invoke("check_system");
  const warnings = [];
  if (!report.uxplay) warnings.push("Installation incomplète : réinstallez AirPlay Receiver.");
  if (report.uxplay && !report.firewall) {
    warnings.push("Le pare-feu n’autorise pas UxPlay sur ce réseau.");
  }
  if (report.public_network && saved && !saved.pin) {
    warnings.push("Réseau public sans code : tout appareil de ce réseau peut afficher son écran ici.");
  }
  $("warning-list").replaceChildren(
    ...warnings.map((text) => Object.assign(document.createElement("li"), { textContent: text })),
  );
  $("warnings").hidden = warnings.length === 0;
  $("firewall").hidden = !report.uxplay || report.firewall;
}

function fillForm(config) {
  saved = config;
  for (const field of form.elements) {
    if (!field.name) continue;
    if (field.type === "checkbox") field.checked = config[field.name];
    else field.value = config[field.name];
  }
  showSummary(config);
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

let hideSaveBar = null;
function saveBar(message, canSave) {
  clearTimeout(hideSaveBar);
  $("savebar").hidden = false;
  $("saved").textContent = message;
  $("submit").hidden = !canSave;
}

function markDirty(event) {
  if (event.target.form !== form) return;
  saveBar(isOff() ? "Modifications non enregistrées." : "Le récepteur redémarrera.", true);
}
document.addEventListener("input", markDirty);
document.addEventListener("change", markDirty);

// Un champ refusé dans une vue cachée : l'ouvrir pour que le message soit visible.
form.addEventListener("invalid", () => show("settings"), true);

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  const config = readForm();
  try {
    await invoke("save_config", { config });
    saved = config;
    showSummary(config);
    saveBar("Enregistré.", false);
    hideSaveBar = setTimeout(() => ($("savebar").hidden = true), 2000);
    checkSystem();
  } catch (error) {
    saveBar(String(error), true);
  }
});

function toggle() {
  invoke(isOff() ? "start_server" : "stop_server").catch(() => {}); // l'erreur arrive par « status »
}
$("toggle").addEventListener("click", toggle);

$("rename").addEventListener("click", () => {
  show("settings");
  form.elements.name.select();
});

$("firewall").addEventListener("click", async () => {
  try {
    await invoke("add_firewall_rule");
    await checkSystem();
  } catch (error) {
    $("notice").textContent = error;
  }
});

async function copyLogs() {
  await navigator.clipboard.writeText(logs.join("\n"));
  $("copy").textContent = "Copié";
  setTimeout(() => ($("copy").textContent = "Copier"), 1500);
}
$("copy").addEventListener("click", copyLogs);

/* Apparence : sombre par défaut, choix gardé sur ce PC. La barre de titre suit. */
function applyMode(mode) {
  document.documentElement.dataset.mode = mode;
  document.querySelector(`input[name="mode"][value="${mode}"]`).checked = true;
  window.__TAURI__.window?.getCurrentWindow().setTheme(mode === "system" ? null : mode).catch(() => {});
}
function setMode(mode) {
  localStorage.setItem("theme", mode);
  applyMode(mode);
}
for (const radio of document.querySelectorAll('input[name="mode"]')) {
  radio.addEventListener("change", () => setMode(radio.value));
}
applyMode(document.documentElement.dataset.mode);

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
  $("notice").textContent = "";
  try {
    if (update.available) {
      updateButton.textContent = "Téléchargement…";
      await invoke("install_update");
    } else {
      await checkUpdate();
      if (!update.available) updateButton.textContent = "À jour";
    }
  } catch (error) {
    $("notice").textContent = error;
  }
  updateButton.disabled = false;
  setTimeout(() => (updateButton.textContent = "Mettre à jour"), 2000);
});

// Sans réseau, le bouton reste neutre ; un clic réessaie.
const silentCheck = () => checkUpdate().catch(() => {});
silentCheck();
setInterval(silentCheck, 6 * 3600 * 1000);

/* Palette Ctrl+K. */
const palette = $("palette");
const input = $("palette-input");
let matches = [];
let selected = 0;

function setAndSave(name, value) {
  form.elements[name].value = value;
  form.requestSubmit();
}

function commands() {
  return [
    [isOff() ? "Démarrer le récepteur" : "Arrêter le récepteur", toggle],
    ["Redémarrer le récepteur", () => invoke("start_server").catch(() => {})],
    ["Ouvrir les réglages", () => show("settings")],
    ["Voir le journal", () => show("journal")],
    ["Copier le journal", copyLogs],
    ["Résolution 1080p", () => setAndSave("resolution", "1920x1080")],
    ["Résolution 4K", () => setAndSave("resolution", "3840x2160")],
    ["30 images par seconde", () => setAndSave("fps", "30")],
    ["60 images par seconde", () => setAndSave("fps", "60")],
    ["Thème clair", () => setMode("light")],
    ["Thème sombre", () => setMode("dark")],
    ["Mettre à jour", () => updateButton.click()],
  ];
}

const plain = (text) => text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

function renderPalette() {
  const query = plain(input.value.trim());
  matches = commands().filter(([label]) => plain(label).includes(query));
  selected = Math.min(selected, Math.max(matches.length - 1, 0));
  $("palette-list").replaceChildren(
    ...matches.map(([label], i) => {
      const item = Object.assign(document.createElement("li"), { id: `command-${i}`, textContent: label });
      item.setAttribute("role", "option");
      item.setAttribute("aria-selected", i === selected);
      item.addEventListener("click", () => run(i));
      return item;
    }),
  );
  input.setAttribute("aria-activedescendant", matches.length ? `command-${selected}` : "");
  $(`command-${selected}`)?.scrollIntoView({ block: "nearest" });
}

function run(index) {
  const command = matches[index];
  palette.close();
  command?.[1]();
}

function openPalette() {
  if (palette.open) return palette.close();
  input.value = "";
  selected = 0;
  renderPalette();
  palette.showModal();
  input.focus();
}

input.addEventListener("input", () => {
  selected = 0;
  renderPalette();
});
input.addEventListener("keydown", (event) => {
  if (event.key === "Enter") run(selected);
  else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    const step = event.key === "ArrowDown" ? 1 : -1;
    selected = (selected + step + matches.length) % (matches.length || 1);
    renderPalette();
  } else return;
  event.preventDefault();
});
palette.addEventListener("click", (event) => {
  if (event.target === palette) palette.close();
});
document.addEventListener("keydown", (event) => {
  if (event.ctrlKey && !event.altKey && event.key.toLowerCase() === "k") {
    event.preventDefault();
    openPalette();
  }
});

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
