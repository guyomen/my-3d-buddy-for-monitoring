// The "Mes ventilateurs" window: draws the case from config.toml, follows the live speeds, and asks the application to
// save what is set up.
import { PLACES, commandName, coolsProcessor, draftOf, leavesProcessor, listedCommands, placeInfo, placeNames, placesOf, sharing,
  spinRate, summary, toSave } from "./airflow.js";
import { el, svg } from "./dom.js";
import { degres } from "./format.js";

const $ = (id) => document.getElementById(id);
const call = (command, details) => window.__TAURI__.core.invoke(command, details);
const still = window.matchMedia("(prefers-reduced-motion: reduce)");

let setup = { places: [], driven: [], error: null };
let live = null;
let draft = null; // what is being set up; null outside "Configurer"
let chosen = null; // the place whose panel is open
let drawn = ""; // what the drawing shows: rebuilt only when it changes, so the fans keep turning
let spinners = []; // [place, animation, fan]

const shown = () => (draft ?? draftOf(setup)).places;
const nameOf = (id) => {
  const name = live?.commands.find((c) => c.id === id)?.name;
  if (name) return commandName(name);
  return setup.driven.find((f) => f.commande === id)?.nom ?? id;
};

// ---------------------------------------------------------------- the diagram

// Where each place stands in the 380 × 460 drawing: its fans in a row or a column, and which way is outside
const SEATS = {
  haut: { x: 190, y: 94, along: "x", span: 168, max: 15, out: [0, -1], wall: 64 },
  bas: { x: 190, y: 366, along: "x", span: 168, max: 15, out: [0, 1], wall: 396 },
  arriere: { x: 117, y: 230, along: "y", span: 216, max: 16, out: [-1, 0], wall: 88 },
  avant: { x: 263, y: 230, along: "y", span: 216, max: 16, out: [1, 0], wall: 292 },
  processeur: { x: 190, y: 146, along: "x", span: 104, max: 20 },
  gpu: { x: 190, y: 270, along: "x", span: 104, max: 15 },
};

const points = (list) => list.map((p) => p.join(",")).join(" ");
const BLADES = [0, 72, 144, 216, 288];

function drawFan(x, y, r, kind) {
  const blades = svg("g", { classe: "blades" }, ...BLADES.map((turn) => svg("path",
    { d: `M0 0 Q${r * 0.15} ${-r * 0.75} ${r * 0.62} ${-r * 0.6} Q${r * 0.55} ${-r * 0.15} 0 0Z`, transform: `rotate(${turn})` })));
  const fan = svg("g", { classe: `fan ${kind}`, transform: `translate(${x} ${y})` },
    svg("circle", { classe: "ring", r }), blades, svg("circle", { classe: "hub", r: r * 0.2 }));
  return { fan, blades };
}

// Across the wall, beside a fan: into the case for an intake, out of it for an exhaust
function drawArrow({ out: [dx, dy], wall }, x, y, sens) {
  const [cx, cy] = dx ? [wall, y] : [x, wall], way = sens === "sort" ? 1 : -1;
  const at = (along, across) => [cx + dx * along * way + dy * across, cy + dy * along * way + dx * across];
  return svg("g", { classe: `arrow ${sens === "sort" ? "out" : "in"}` },
    svg("polyline", { points: points([at(-12, 0), at(7, 0)]) }),
    svg("polygon", { points: points([at(13, 0), at(4, 5), at(4, -5)]) }));
}

// An empty place: where its fans would be
function drawEmpty(key, { x, y, along }) {
  if (key === "processeur") return svg("circle", { classe: "seat", cx: x, cy: y, r: 20 });
  const [width, height] = along === "x" ? [96, 28] : [28, 96];
  return svg("rect", { classe: "seat", x: x - width / 2, y: y - height / 2, width, height, rx: 8 });
}

function draw(places) {
  const signature = JSON.stringify(PLACES.map((p) => [places[p.key]?.nombre ?? 0, places[p.key]?.sens]));
  if (signature === drawn) return;
  drawn = signature;
  spinners.forEach(([, animation]) => animation?.cancel());
  spinners = [];
  const parts = [
    svg("rect", { classe: "shell", x: 88, y: 64, width: 204, height: 332, rx: 10 }),
    // The processor's heatsink, and the graphics card held at the rear
    ...Array.from({ length: 11 }, (_, i) => svg("line", { classe: "part", x1: 160 + i * 6, y1: 120, x2: 160 + i * 6, y2: 172 })),
    svg("rect", { classe: "part", x: 132, y: 251, width: 116, height: 38, rx: 6 }),
  ];
  for (const { key, sens } of PLACES) {
    const seat = SEATS[key], entry = places[key], count = entry?.nombre ?? 0;
    const group = svg("g", {});
    const r = Math.min(seat.max, seat.span / (2 * (count || 1)) - 1), step = Math.min(2 * seat.max + 4, seat.span / (count || 1));
    const width = seat.along === "x" ? seat.span : 36, height = seat.along === "x" ? 36 : seat.span;
    group.append(svg("rect", { classe: "zone", x: seat.x - width / 2, y: seat.y - height / 2, width, height }));
    if (!count) group.append(drawEmpty(key, seat));
    for (let i = 0; i < count; i++) {
      const offset = (i - (count - 1) / 2) * step;
      const [x, y] = seat.along === "x" ? [seat.x + offset, seat.y] : [seat.x, seat.y + offset];
      const direction = sens ? entry.sens ?? sens : null;
      const { fan, blades } = drawFan(x, y, r, direction ? (direction === "sort" ? "out" : "in") : "");
      group.append(fan);
      if (direction) group.append(drawArrow(seat, x, y, direction));
      spinners.push([key, null, { fan, blades }]);
    }
    group.addEventListener("click", () => choose(key));
    parts.push(group);
  }
  $("drawing").replaceChildren(...parts);
}

// The animation is made once per blade, then only its speed changes: the blades never jump at a poll
function spin(places) {
  for (const spinner of spinners) {
    const [key, , { fan, blades }] = spinner, { rpm } = placeInfo(key, places[key], live);
    fan.classList.toggle("still", !rpm);
    const rate = still.matches ? 0 : spinRate(rpm);
    if (!spinner[1] && rate) {
      spinner[1] = blades.animate([{ transform: "rotate(0deg)" }, { transform: "rotate(360deg)" }],
        { duration: 1000, iterations: Infinity });
    }
    if (still.matches) spinner[1]?.cancel();
    else if (spinner[1] && spinner[1].playbackRate !== rate) spinner[1].updatePlaybackRate(rate);
  }
}

const labels = Object.fromEntries(PLACES.map(({ key }) => {
  const button = el("button", { type: "button", classe: `place place-${key}` });
  button.addEventListener("click", () => choose(key));
  $("case").append(button);
  return [key, button];
}));

function label(places) {
  const shared = sharing(places);
  for (const { key, name, sens } of PLACES) {
    const button = labels[key], info = placeInfo(key, places[key], live), link = shared[key];
    const direction = sens && !info.empty ? ((places[key].sens ?? sens) === "sort" ? "l'air sort" : "l'air entre") : "";
    // Above and below the case there is width to spare, but little height
    const lines = key === "haut" || key === "bas" ? [info.lines.join(" · ")] : info.lines;
    const content = [name, link?.mark ?? "", ...lines, link?.text ?? ""];
    button.disabled = !draft;
    if (draft) button.setAttribute("aria-pressed", String(chosen === key));
    else button.removeAttribute("aria-pressed");
    // The arrows are drawings: a screen reader hears the direction from the label
    button.setAttribute("aria-label", [name, direction, ...info.lines, link?.text].filter(Boolean).join(", "));
    const said = content.join("|");
    if (button.dataset.said === said) continue;
    button.dataset.said = said;
    button.replaceChildren(
      el("strong", { texte: name }, ...(link ? [el("span", { classe: "mark", texte: ` ${link.mark}` })] : [])),
      ...lines.map((line) => el("span", { texte: line })),
      ...(link ? [el("span", { classe: "note", texte: link.text })] : []));
  }
}

// ---------------------------------------------------------------- the setup

function choose(key) {
  if (!draft) return;
  chosen = key;
  render();
  $("panel").querySelector("select")?.focus();
  $("panel").scrollIntoView({ block: "nearest" });
}

const entry = (key) => (draft.places[key] ??= { nombre: 0, sens: PLACES.find((p) => p.key === key).sens, commande: null });

function commandOptions(current) {
  const ids = (live?.commands ?? []).map((c) => c.id);
  if (current && !ids.includes(current)) ids.push(current);
  return [["", "Aucune, ou branché ailleurs"], ...ids.map((id) => {
    const command = live?.commands.find((c) => c.id === id);
    const speed = !command ? "vitesse inconnue" : command.rpm === null ? "vitesse inconnue" : `${Math.round(command.rpm)} tr/min`;
    return [id, `${nameOf(id)} — ${speed}`];
  })];
}

let panelShows = "";
function panel() {
  $("panel").hidden = !chosen;
  if (!chosen) return;
  const { key, name, sens } = PLACES.find((p) => p.key === chosen), e = entry(key);
  const options = commandOptions(e.commande);
  const signature = JSON.stringify([key, e.nombre > 0, options.map(([id]) => id)]);
  if (signature !== panelShows) {
    panelShows = signature;
    const count = el("select", { id: "count" }, ...[0, 1, 2, 3, 4, 5, 6].map((n) =>
      el("option", { value: n, texte: n ? String(n) : "0 (vide)" })));
    count.value = e.nombre;
    count.addEventListener("change", () => { e.nombre = Number(count.value); render(); });
    const parts = [el("h2", { texte: name }),
      el("div", { classe: "champ" }, el("label", { for: "count", texte: "Ventilateurs" }), count)];
    if (key === "gpu") {
      parts.push(el("p", { classe: "aide", texte: "La carte graphique règle ses ventilateurs toute seule." }));
    } else if (e.nombre) {
      if (sens) {
        const way = (value, text) => {
          const radio = el("input", { type: "radio", name: "direction", value });
          radio.checked = (e.sens ?? sens) === value;
          radio.addEventListener("change", () => { e.sens = value; render(); });
          return el("label", {}, radio, el("span", { texte: text }));
        };
        parts.push(el("fieldset", { classe: "directions" }, el("legend", { texte: "L'air" }),
          way("entre", "entre dans le boîtier"), way("sort", "sort du boîtier")));
      }
      const list = el("select", { id: "command" }, ...options.map(([value, texte]) => el("option", { value, texte })));
      list.value = e.commande ?? "";
      list.addEventListener("change", () => { e.commande = list.value || null; render(); });
      parts.push(el("div", { classe: "champ" }, el("label", { for: "command", texte: "Commande" }), list));
    }
    // The focus stays on the same field of the rebuilt panel
    const focused = $("panel").contains(document.activeElement) ? document.activeElement.id : "";
    $("panel").replaceChildren(...parts);
    if (focused) $(focused)?.focus();
  } else if ($("command")) {
    // Only the speeds: the list stays as it is under the mouse
    options.forEach(([, texte], i) => { if ($("command").options[i].textContent !== texte) $("command").options[i].textContent = texte; });
  }
}

const rows = new Map();
function commandRow(id) {
  const fan = (draft.driven[id] ??= { on: false, fresh: true, minimum: "50", arret: false });
  const speed = el("span", {}), title = el("h3", {}, el("strong", {}), speed), who = el("p", { classe: "who" });
  const on = el("input", { type: "checkbox" }), stops = el("input", { type: "checkbox" });
  const minimum = el("input", { type: "number", min: 1, max: 100, id: `min-${rows.size}` });
  [on.checked, stops.checked, minimum.value] = [fan.on, fan.arret, fan.minimum];
  const stopsLine = el("label", { classe: "coche" }, stops, el("span", { texte: "Peut s'arrêter au calme" }));
  const warning = el("p", { classe: "warning",
    texte: "Le minimum doit être une vitesse où il tourne encore. Essayez-le avant de vous y fier : trop bas, il s'arrête." });
  const moved = el("p", { classe: "warning",
    texte: "Jusqu'ici, il refroidissait le processeur. S'il est bien sur le ventirad, placez-le sur Proc : sinon, il sera "
      + "réglé comme un ventilateur du boîtier." });
  const details = el("div", {}, moved,
    el("div", { classe: "champ" }, el("label", { for: minimum.id, texte: "Minimum, en %" }), minimum), stopsLine, warning);
  on.addEventListener("change", () => { fan.on = on.checked; render(); });
  stops.addEventListener("change", () => { fan.arret = stops.checked; });
  minimum.addEventListener("input", () => { fan.minimum = minimum.validity.badInput ? "?" : minimum.value; });
  const node = el("div", { classe: "command" }, title, who,
    el("label", { classe: "coche" }, on, el("span", { texte: "Vigie règle sa vitesse" })), details);
  return { node, title: title.firstChild, speed, who, details, stopsLine, warning, moved, fan };
}

function commandList() {
  const ids = listedCommands(draft, setup, live);
  $("nothing-listed").hidden = ids.length > 0;
  const nodes = ids.map((id) => {
    if (!rows.has(id)) rows.set(id, commandRow(id));
    const row = rows.get(id), command = live?.commands.find((c) => c.id === id), places = placesOf(draft.places, id);
    row.title.textContent = nameOf(id);
    row.speed.textContent = command?.rpm == null ? "vitesse inconnue" : `${Math.round(command.rpm)} tr/min`;
    row.who.textContent = places.length ? placeNames(places) : "pas encore placé";
    row.details.hidden = !row.fan.on;
    row.stopsLine.hidden = coolsProcessor(draft, setup, id);
    row.moved.hidden = !leavesProcessor(draft, setup, id);
    row.warning.hidden = !row.fan.fresh;
    return row.node;
  });
  // Moving a node takes its focus away: only when the list changes
  const list = $("commands");
  if (nodes.length !== list.children.length || nodes.some((node, i) => list.children[i] !== node)) {
    const focused = document.activeElement;
    list.replaceChildren(...nodes);
    if (list.contains(focused)) focused.focus();
  }
}

// ---------------------------------------------------------------- everything together

function render() {
  const places = shown(), empty = !PLACES.some((p) => places[p.key]?.nombre);
  draw(places);
  spin(places);
  label(places);
  $("case").classList.toggle("configuring", Boolean(draft));
  $("invitation").hidden = Boolean(draft) || !empty || Boolean(setup.error);
  $("pick").hidden = !draft || Boolean(chosen);
  $("summary").hidden = empty;
  $("summary").textContent = summary(places);
  $("setup").hidden = !draft;
  $("configure").hidden = Boolean(draft);
  $("file-error").textContent =
    setup.error ? `config.toml contient une erreur, à corriger avant d'enregistrer :\n${setup.error}` : "";
  for (const button of document.querySelectorAll("[data-mode]")) {
    button.setAttribute("aria-pressed", String(button.dataset.mode === live?.mode));
    button.disabled = !live?.available;
  }
  $("mode-help").hidden = !live || live.available;
  $("cpu").textContent = degres(live?.cpu ?? null);
  $("gpu").textContent = degres(live?.gpu ?? null);
  $("no-reading").textContent = live && !live.readings
    ? "Je n'ai pas de mesures : LibreHardwareMonitor est-il lancé ? Les vitesses reviendront avec lui." : "";
  if (draft) {
    panel();
    commandList();
  }
}

async function read() {
  setup = await call("read_fans");
  render();
}

async function poll() {
  // Without readings, the names stay, never the speeds: what is being set up keeps its place
  const silent = () => (live?.commands ?? []).map((c) => ({ ...c, rpm: null, value: null }));
  try {
    const next = await call("fan_state");
    live = next.readings ? next : { ...next, commands: silent() };
  } catch {
    live = live && { ...live, readings: false, cpu: null, gpu: null, commands: silent() };
  }
  render();
}

function leave(message = "") {
  draft = chosen = null;
  panelShows = "";
  rows.clear();
  $("commands").replaceChildren();
  $("error").textContent = "";
  $("saved").textContent = message;
  render();
  $("configure").focus();
}

$("configure").addEventListener("click", async () => {
  try {
    await read();
  } catch (error) {
    $("saved").textContent = String(error);
    return;
  }
  draft = draftOf(setup);
  $("saved").textContent = "";
  render();
  labels.haut.focus();
});

$("cancel").addEventListener("click", () => leave());

$("setup").addEventListener("input", () => { $("error").textContent = ""; });
let saving = false;
$("setup").addEventListener("submit", async (event) => {
  event.preventDefault();
  if (saving) return;
  saving = true;
  $("error").textContent = "";
  try {
    await call("save_fans", { before: setup, ...toSave(draft, setup, live, nameOf) });
    await read();
    await poll();
    leave("C'est enregistré, et appliqué dans quelques secondes.");
  } catch (error) {
    $("error").textContent = String(error);
  } finally {
    saving = false;
  }
});

for (const button of document.querySelectorAll("[data-mode]")) {
  button.addEventListener("click", async () => {
    try {
      await call("choose_fan_mode", { key: button.dataset.mode });
      await poll();
    } catch (error) {
      $("saved").textContent = String(error);
    }
  });
}

still.addEventListener("change", () => { drawn = ""; render(); });
// config.toml may have been changed in Notepad meanwhile; what is being set up is left alone
window.addEventListener("focus", () => { if (!draft) read().catch(() => {}); });

read().catch((error) => { $("saved").textContent = String(error); });
// One at a time: a slow answer is not asked again before it comes
(async function follow() {
  await poll();
  setTimeout(follow, 1000);
})();
