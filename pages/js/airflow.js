// The parts of the fans window that need neither a browser nor the application.

// The six places of a case, in the order the diagram is read. `sens`: where a case fan usually blows.
export const PLACES = [
  { key: "haut", name: "Haut", sens: "sort" },
  { key: "bas", name: "Bas", sens: "entre" },
  { key: "arriere", name: "Arrière", sens: "sort" },
  { key: "avant", name: "Avant", sens: "entre" },
  { key: "processeur", name: "Proc", sens: null },
  { key: "gpu", name: "GPU", sens: null },
];
const MARKS = ["◆", "●", "▲"];

export const commandName = (name) => name.replace(/^Fan #(\d+)/, "n° $1");

// "Haut, Bas et Avant"
export function placeNames(keys) {
  const names = PLACES.filter((p) => keys.includes(p.key)).map((p) => p.name);
  return names.length > 1 ? `${names.slice(0, -1).join(", ")} et ${names.at(-1)}` : names.join("");
}

// The places that have a fan and use this command
export const placesOf = (places, id) => PLACES.map((p) => p.key).filter((key) => places[key]?.nombre && places[key].commande === id);

// Turns per second: slowed down so that the eye can follow, and stopped at 0
export const spinRate = (rpm) => (rpm > 0 ? Math.min(rpm / 600, 2.5) : 0);

// What a place shows. `live` is fan_state's answer; nothing of an old reading is ever shown.
export function placeInfo(key, entry, live) {
  if (!entry?.nombre) return { empty: true, rpm: null, lines: ["vide"] };
  const command = live?.readings ? live.commands.find((c) => c.id === entry.commande) : null;
  const rpm = (key === "gpu" ? (live?.readings ? live.gpu_rpm : null) : command?.rpm) ?? null;
  const speed = rpm === null ? "vitesse inconnue" : rpm === 0 ? "à l'arrêt" : `${Math.round(rpm)} tr/min`;
  const value = command ? (command.value === null ? "BIOS" : `${Math.round(command.value)} %`) : null;
  return { empty: false, rpm, lines: value ? [speed, value] : [speed] };
}

// Places driven by the same command: the same mark, and the others' names
export function sharing(places) {
  const shared = {};
  let group = 0;
  for (const id of new Set(PLACES.map((p) => places[p.key]).filter((e) => e?.nombre && e.commande).map((e) => e.commande))) {
    const keys = placesOf(places, id);
    if (keys.length < 2) continue;
    const mark = MARKS[group++ % MARKS.length];
    for (const key of keys) shared[key] = { mark, text: `commande partagée avec ${placeNames(keys.filter((k) => k !== key))}` };
  }
  return shared;
}

export function summary(places) {
  const count = (sens) => PLACES.filter((p) => p.sens && places[p.key]?.sens === sens).reduce((n, p) => n + places[p.key].nombre, 0);
  const [inside, outside] = [count("entre"), count("sort")];
  const fans = (n) => (n ? `${n} ventilateur${n > 1 ? "s" : ""}` : "aucun ventilateur");
  const they = (n) => (n > 1 ? "le font" : "le fait");
  if (!inside && !outside) return "L'air : aucun ventilateur du boîtier n'est placé.";
  const first = inside ? `${fans(inside)} ${they(inside)} entrer` : "aucun ventilateur ne le fait entrer";
  const second = outside ? `${outside} ${they(outside)} sortir` : "aucun ne le fait sortir";
  return `L'air : ${first}, ${second}.`;
}

// config.toml's list of places, by key
export const byKey = (places) => Object.fromEntries(places.map((p) =>
  [p.place, { nombre: p.nombre, sens: p.sens ?? null, commande: p.commande ?? null }]));

// What the setup starts from: config.toml's places and driven fans
export function draftOf(setup) {
  const places = byKey(setup.places);
  const driven = Object.fromEntries(setup.driven.map((f) =>
    [f.commande, { on: true, fresh: false, minimum: String(f.minimum), arret: f.arret }]));
  return { places, driven };
}

// The commands the setup asks about: used by a place, or already in config.toml, or just ticked
export function listedCommands(draft, setup, live) {
  const used = Object.values(draft.places).filter((e) => e.nombre && e.commande).map((e) => e.commande);
  const ids = new Set([...used, ...setup.driven.map((f) => f.commande)]);
  const order = (live?.commands ?? []).map((c) => c.id).filter((id) => ids.has(id));
  return [...new Set([...order, ...ids])];
}

const wasForProcessor = (setup, id) => setup.driven.some((f) => f.commande === id && f.genre === "processeur");

// The processor's fan never stops. Placed nowhere yet, config.toml says what it is
export function coolsProcessor(draft, setup, id) {
  const keys = placesOf(draft.places, id);
  return keys.length ? keys.includes("processeur") : wasForProcessor(setup, id);
}

// It cooled the processor until now, and the diagram says otherwise: maybe a mistake, worth a warning
export const leavesProcessor = (draft, setup, id) => wasForProcessor(setup, id) && !coolsProcessor(draft, setup, id);

// What save_fans receives. Throws, in French, on a minimum that is not a number.
export function toSave(draft, setup, live, nameOf) {
  const places = PLACES.filter((p) => draft.places[p.key]?.nombre).map((p) => {
    const e = draft.places[p.key];
    return { place: p.key, nombre: e.nombre, sens: p.sens ? e.sens ?? p.sens : null, commande: p.key === "gpu" ? null : e.commande };
  });
  const driven = listedCommands(draft, setup, live).filter((id) => draft.driven[id]?.on).map((id) => {
    const { minimum, arret } = draft.driven[id], value = Number(minimum);
    if (String(minimum).trim() === "" || !Number.isFinite(value)) throw `Minimum du ${nameOf(id)} : un nombre est attendu.`;
    return { commande: id, minimum: value, arret: arret && !coolsProcessor(draft, setup, id) };
  });
  return { places, driven };
}
