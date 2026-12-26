const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);
const form = $("settings");
const logs = [];
let current = "stopped";

/* Pour chaque état : le titre, et la consigne s'il y en a une. */
const LABELS = {
  stopped: ["À l’arrêt", ""],
  starting: ["Démarrage", ""],
  waiting: ["En attente d’un iPhone", "Centre de contrôle › Recopie de l’écran › {nom}"],
  connected: ["Diffusion en cours", "Alt+Entrée dans la vidéo pour le plein écran"],
  error: ["Arrêt inattendu", "Remettez l’interrupteur sur marche."],
};
const isOff = () => ["stopped", "error"].includes(current);

/* Trois vues. Le mot en bas à gauche mène aux paramètres, puis ramène en arrière (ou Échap). */
const VIEWS = { home: "home", journal: "journal", settings: "settings-view" };
function show(view) {
  for (const [name, id] of Object.entries(VIEWS)) $(id).hidden = name !== view;
  $("nav").textContent = view === "home" ? "Paramètres" : "Retour";
  $("nav").dataset.view = view === "home" ? "settings" : "home";
  if (view === "journal") renderLogs();
}
document.addEventListener("click", (event) => {
  const view = event.target.closest?.("button[data-view]")?.dataset.view;
  if (view) show(view);
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !$("palette").open) show("home");
});

/* Durée de la session, comptée seulement si la connexion a eu lieu sous nos yeux. */
let since = null;
let clock = null;
function sessionClock() {
  const seconds = Math.floor((Date.now() - since) / 1000);
  const two = (n) => String(n).padStart(2, "0");
  $("detail").textContent = `${two(Math.floor(seconds / 60))}:${two(seconds % 60)} › ${LABELS.connected[1]}`;
}

function showStatus({ state, device, message, pin }) {
  const connecting = state === "connected" && current !== "connected";
  const leaving = current === "connected" && state !== "connected";
  current = state;
  let [title, detail] = LABELS[state];
  detail = detail.replace("{nom}", () => saved?.name ?? "ce PC");
  if (state === "connected" && device) title = device;
  if (pin) detail = "Tapez ce code sur l’iPhone";
  document.body.dataset.state = state;
  if (connecting) takeOff();
  if (leaving) comeBack();
  // Les poses de l'envol se chargent pendant l'attente et se libèrent à l'arrêt.
  if (!connecting && !leaving) window.__TAURI__.event.emitTo("envol", "prepare", state === "waiting" || state === "connected" ? finish() : null);
  $("state").textContent = title;
  $("state").hidden = Boolean(pin);
  $("detail").textContent = message ?? detail;
  if (state === "error") {
    const link = Object.assign(document.createElement("button"), { type: "button", className: "word", textContent: "Journal" });
    link.dataset.view = "journal";
    $("detail").append(link);
  }
  $("toggle").setAttribute("aria-checked", !isOff());

  $("pin").hidden = !pin;
  $("pin").replaceChildren(...[...(pin ?? "")].map((digit) => Object.assign(document.createElement("span"), { textContent: digit })));
  if (pin) show("home");

  if (connecting) {
    since = Date.now();
    clock = setInterval(sessionClock, 1000);
    sessionClock();
  } else if (state !== "connected") {
    clearInterval(clock);
  }
}

/* L'envol : à la connexion, l'iPhone quitte la scène et devient la fenêtre vidéo ; à la fin, il revient.
   Le trajet se joue dans un calque à part (envol.js), ici on dit seulement d'où il part. */
const still = matchMedia("(prefers-reduced-motion: reduce)");
const lightFinish = () => {
  const mode = document.documentElement.dataset.mode;
  return mode === "light" || (mode === "system" && systemLight.matches);
};
const finish = () => (lightFinish() ? "clair" : "sombre");

/* Place de l'iPhone dans la page. Ces trois repères sont donnés par design/blender/scene.py (« depart »). */
function phoneRect() {
  const box = document.querySelector(".scene").getBoundingClientRect();
  const width = Math.min(box.width, (box.height * 1920) / 924);
  const height = (width * 924) / 1920;
  const size = width * .20725;
  return {
    x: box.x + (box.width - width) / 2 + width * .29393 - size / 2,
    y: box.y + (box.height - height) / 2 + height * .70453 - size / 2,
    w: size,
    h: size,
  };
}
const setPhone = (place) => (document.body.dataset.phone = place);

async function fly(back) {
  if (still.matches || $("home").hidden || document.hidden) return false;
  return invoke("fly", { phone: phoneRect(), light: lightFinish(), back }).catch(() => false);
}
async function takeOff() {
  if (!(await fly(false))) setPhone("away");
}
async function comeBack() {
  if (!(await fly(true))) setPhone("home");
}
listen("lifted", () => current === "connected" && setPhone("away"));
listen("returned", () => current !== "connected" && setPhone("home"));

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

/* La ligne de télémétrie : ce qui est en vigueur, rien d'autre. */
function showSummary(config) {
  $("t-host").textContent = config.name;
  $("t-resolution").textContent = form.elements.resolution.querySelector(`[value="${config.resolution}"]`)?.text ?? config.resolution;
  $("t-fps").textContent = `${config.fps} FPS`;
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
  const start = isOff();
  $("toggle").setAttribute("aria-checked", start); // le curseur suit le doigt ; l'état réel arrive par « status »
  invoke(start ? "start_server" : "stop_server").catch(() => $("toggle").setAttribute("aria-checked", !isOff()));
}
$("toggle").addEventListener("click", toggle);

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
  setCaption();
}
const systemLight = matchMedia("(prefers-color-scheme: light)");
function setCaption() {
  invoke("set_caption", { light: lightFinish() }).catch(() => {});
}
systemLight.addEventListener("change", setCaption);
function setMode(mode) {
  localStorage.setItem("theme", mode);
  applyMode(mode);
}
for (const radio of document.querySelectorAll('input[name="mode"]')) {
  radio.addEventListener("change", () => setMode(radio.value));
}
applyMode(document.documentElement.dataset.mode);

/* Le numéro de version sert aussi de mise à jour : vérifiée au lancement, puis toutes les six heures. */
const versionButton = $("version");
let update = { available: null };

function showVersion() {
  versionButton.textContent = update.available ? `V${update.current} › Installer V${update.available}` : update.current ? `V${update.current}` : "Version";
  versionButton.title = update.available ? "Installe la mise à jour et redémarre" : "Rechercher une mise à jour";
}
window.__TAURI__.app.getVersion().then((version) => {
  update.current ??= version;
  showVersion();
});
async function checkUpdate() {
  update = await invoke("check_update");
  showVersion();
}

versionButton.addEventListener("click", async () => {
  versionButton.disabled = true;
  $("notice").textContent = "";
  try {
    if (update.available) {
      versionButton.textContent = "Téléchargement…";
      await invoke("install_update");
    } else {
      versionButton.textContent = "Recherche…";
      await checkUpdate();
      if (!update.available) versionButton.textContent = `V${update.current} à jour`;
    }
  } catch (error) {
    $("notice").textContent = error;
    showVersion();
  }
  versionButton.disabled = false;
  setTimeout(showVersion, 2000);
});

// Sans réseau, le numéro reste seul ; un clic réessaie.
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
    ["Ouvrir les paramètres", () => show("settings")],
    ["Voir le journal", () => show("journal")],
    ["Copier le journal", copyLogs],
    ["Résolution 1080p", () => setAndSave("resolution", "1920x1080")],
    ["Résolution 4K", () => setAndSave("resolution", "3840x2160")],
    ["30 images par seconde", () => setAndSave("fps", "30")],
    ["60 images par seconde", () => setAndSave("fps", "60")],
    ["Finition aluminium clair", () => setMode("light")],
    ["Finition anthracite", () => setMode("dark")],
    ["Mettre à jour", () => versionButton.click()],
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
