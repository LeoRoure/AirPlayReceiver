/* L'envol : l'iPhone quitte sa cale, tourne face à nous et grandit jusqu'à la place de la vidéo.
   Les poses viennent de design/blender/scene.py ; ici, seulement le trajet, l'échelle et la pose à montrer. */
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const POSES = 28;
/* Dans une pose de 17,6 cm de côté, l'écran de l'iPhone fait 6,56 x 14,36 cm. */
const SCREEN = { w: 6.56 / 17.6, h: 14.36 / 17.6 };
const OUT = 1050;
const BACK = 620;

const canvas = document.getElementById("phone");
const brush = canvas.getContext("2d");
let theme = null;
let poses = [];

/* Décodées pendant l'attente, pour partir sans délai. */
async function load(name) {
  if (theme === name) return poses;
  theme = name;
  poses.forEach((pose) => pose.close());
  poses = [];
  const loaded = await Promise.all(Array.from({ length: POSES }, async (_, i) => {
    const image = new Image();
    image.src = `art/envol/${name}-${String(i).padStart(2, "0")}.webp`;
    await image.decode();
    return createImageBitmap(image);
  }));
  if (theme === name) poses = loaded;
  return loaded;
}
function unload() {
  theme = null;
  poses.forEach((pose) => pose.close());
  poses = [];
}

/* cubic-bezier(.77, 0, .175, 1) : ce qui se déplace à l'écran part et s'arrête en douceur. */
function ease(t) {
  const at = (a, b, u) => 3 * a * u * (1 - u) ** 2 + 3 * b * u * u * (1 - u) + u ** 3;
  let low = 0, high = 1;
  for (let i = 0; i < 24; i++) {
    const u = (low + high) / 2;
    if (at(.77, .175, u) < t) low = u; else high = u;
  }
  return at(0, 1, low);
}
const mix = (a, b, t) => a + (b - a) * t;

/* `t` : 0 posé sur la cale, 1 à la place de la vidéo. */
let shown = -1;
function draw(t, { from, to }) {
  const p = ease(t);
  /* L'iPhone se redresse avant de partir : la rotation devance le trajet. */
  const turn = ease(Math.min(1, t * 1.22));
  const index = Math.round(turn * (POSES - 1));
  if (index !== shown) {
    const pose = poses[index];
    if (canvas.width !== pose.width) canvas.width = canvas.height = pose.width;
    else brush.clearRect(0, 0, canvas.width, canvas.height);
    brush.drawImage(pose, 0, 0);
    shown = index;
  }
  /* Le carré de la pose : posé sur la scène au départ, écran confondu avec la vidéo à l'arrivée. */
  const size = Math.exp(mix(Math.log(from.w), Math.log(to.h / SCREEN.h), p));
  const x = mix(from.x + from.w / 2, to.x + to.w / 2, p);
  const lift = Math.sin(Math.PI * Math.min(1, t * 1.15)) ** 2 * from.h * .22;
  const y = mix(from.y + from.h / 2, to.y + to.h / 2, p) - lift;
  const scale = size / canvas.width / devicePixelRatio;
  canvas.style.transform = `translate(${(x - size / 2) / devicePixelRatio}px, ${(y - size / 2) / devicePixelRatio}px) scale(${scale})`;
}

let run = 0;
function play(flight, duration, backwards) {
  const mine = ++run;
  return new Promise((done) => {
    let start = null;
    const frame = (now) => {
      if (mine !== run) return;
      start ??= now;
      const t = Math.min(1, (now - start) / duration);
      draw(backwards ? 1 - t : t, flight);
      if (t < 1) requestAnimationFrame(frame);
      else done();
    };
    requestAnimationFrame(frame);
  });
}
const fade = (to, duration) => canvas.animate([{ opacity: getComputedStyle(canvas).opacity }, { opacity: to }], { duration, easing: "cubic-bezier(.23, 1, .32, 1)", fill: "forwards" }).finished;

let reveal = null;
let patience = null;
listen("reveal", () => reveal?.());

listen("fly", async ({ payload: flight }) => {
  clearTimeout(patience);
  reveal = null;
  canvas.getAnimations().forEach((animation) => animation.cancel());
  await load(flight.light ? "clair" : "sombre");
  shown = -1;
  draw(flight.back ? 1 : 0, flight);
  canvas.style.opacity = flight.back ? 0 : 1;
  /* L'app retire l'iPhone de la scène une fois celui-ci peint au même endroit. */
  requestAnimationFrame(() => requestAnimationFrame(() => window.__TAURI__.event.emitTo("main", "lifted")));
  if (flight.back) fade(1, 90);
  const mine = run + 1;
  await play(flight, flight.back ? BACK : OUT, flight.back);
  if (flight.back) {
    await window.__TAURI__.event.emitTo("main", "returned");
    await new Promise((next) => setTimeout(next, 80));
  } else {
    /* La vidéo se glisse dessous, puis l'iPhone s'efface devant elle. */
    const ready = new Promise((next) => { reveal = next; patience = setTimeout(next, 6000); });
    await invoke("landed");
    await ready;
    clearTimeout(patience);
    if (mine !== run) return;
    await fade(0, 380);
  }
  if (mine !== run) return;
  canvas.style.opacity = 0;
  canvas.getAnimations().forEach((animation) => animation.cancel());
  await invoke("flight_over");
});

/* Coupure en plein vol : s'effacer sans attendre la vidéo. */
listen("abort", async () => {
  run++;
  await fade(0, 160);
  await invoke("flight_over");
});

/* L'app dit quand préparer les poses, et quand rendre la mémoire. */
listen("prepare", ({ payload }) => (payload ? load(payload) : unload()));
