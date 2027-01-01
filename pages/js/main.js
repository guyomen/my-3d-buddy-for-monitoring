// La page des mesures : interroge l'application à chaque relevé, puis met à jour le personnage, les jauges et les courbes.
import { byKey } from "./airflow.js";
import { creerCartes } from "./cartes.js";
import { creerCourbe } from "./courbes.js";
import { el } from "./dom.js";
import { createCase } from "./fan_case.js";
import { degres, go, insecable, pourcent, tours } from "./format.js";
import { ETATS, NOMS, humeurDe, valeurDe } from "./humeurs.js";
import { creerPersonnage } from "./personnage.js";
import { lireEtat, lireHistorique, readFans, openFans } from "./source.js";

const $ = (id) => document.getElementById(id);
const demo = new URLSearchParams(location.search).get("humeur");    // ?humeur=alerte : voir une humeur sans chauffer le PC, dans un navigateur

const personnage = creerPersonnage($("personnage"));
const afficherCartes = creerCartes($("cartes"));
const courbes = [
  creerCourbe($("courbe-temperatures"), { nom: "Températures des dernières minutes", format: degres, min: 20, max: 100, pas: 20, series: [
    { cle: "cpu_temperature", nom: "Processeur", couleur: "cpu" }, { cle: "gpu_temperature", nom: "Carte graphique", couleur: "gpu" },
    { cle: "disque_temperature", nom: "Disque", couleur: "disque" }] }),
  creerCourbe($("courbe-charges"), { nom: "Charge des dernières minutes", format: pourcent, min: 0, max: 100, pas: 25, series: [
    { cle: "cpu_charge", nom: "Processeur", couleur: "cpu" }, { cle: "gpu_charge", nom: "Carte graphique", couleur: "gpu" }] }),
  creerCourbe($("courbe-memoire"), { nom: "Mémoire occupée des dernières minutes", format: pourcent, min: 0, max: 100, pas: 25, series: [
    { cle: "ram", nom: "RAM", couleur: "ram" }, { cle: "gpu_memoire", nom: "Carte graphique (VRAM)", couleur: "gpu" }] }),
];
const showCase = createCase($("fan-case"));
let histoire = null;

$("open-fans").addEventListener("click", () => openFans().catch(() => {}));
new ResizeObserver(([{ target }]) => target.style.setProperty("--side-height", `${target.offsetHeight}px`)).observe($("side"));

function afficherScene(etat, mesures) {
  const [nom, signe, niveau] = ETATS[etat.etat];
  $("phrase").textContent = insecable(etat.phrase);
  $("gourmands").hidden = !etat.gourmands;
  $("gourmands").textContent = insecable(`Surtout : ${etat.gourmands}.`);
  $("etat").className = `etat niveau-${niveau}`;
  $("etat").querySelector(".pastille").textContent = signe;
  if ($("etat").querySelector(".nom").textContent !== nom) $("etat").querySelector(".nom").textContent = nom;
  $("alertes").replaceChildren(...etat.problemes.map((p) => el("li", { classe: `niveau-${p.niveau}` },
    el("span", { classe: "pastille", texte: "!", "aria-hidden": "true" }), el("span", { texte: NOMS[p.mesure][0] }), el("strong", { texte: valeurDe(p, mesures) }))));
  personnage.changer(humeurDe(etat));
  const alerte = etat.problemes[0];
  document.title = alerte ? `${nom} : ${valeurDe(alerte, mesures)}` : `${nom} – Vigie`;
}

function afficherTableau(releve, mesures) {
  const lignes = Object.entries(NOMS).filter(([cle]) => mesures[cle] != null).map(([cle, [nom, format]]) => {
    const suivies = histoire.points.map((p) => p[cle]).filter((v) => v != null);
    return [nom, format(mesures[cle]), ...(suivies.length ? [format(Math.min(...suivies)), format(Math.max(...suivies))] : ["", ""])];
  });
  for (const v of releve?.ventilateurs ?? []) lignes.push([`Ventilateur du boîtier (${v.nom})`, tours(v.vitesse), "", ""]);
  $("valeurs").replaceChildren(...lignes.map(([nom, ...cases]) => el("tr", {}, el("th", { scope: "row", texte: nom }), ...cases.map((texte) => el("td", { texte })))));
}

function afficherProgrammes(programmes) {
  $("programmes").hidden = !programmes.length;
  $("programmes").querySelector("tbody").replaceChildren(...programmes.map((p) => {
    const nom = el("th", { scope: "row", texte: p.nom });
    if (p.detail.length) nom.append(el("small", { texte: `dont ${p.detail.map(([n, v]) => `${n} ${go(v)}`).join(", ")}` }));
    return el("tr", {}, nom, el("td", { texte: go(p.virtuelle) }), el("td", { texte: go(p.ram) }));
  }));
}

function simuler(etat) {
  const [humeur, cause] = demo.split("-");
  const mesure = cause === "place" ? "ram" : "cpu_temperature", niveau = { attention: 1, alerte: 2 }[humeur];
  return { ...etat, etat: humeur, phrase: `(Démonstration de l'humeur « ${ETATS[humeur][0]} ».)`, problemes: niveau ? [{ mesure, niveau }] : [] };
}

// Only once fans have been placed in "Mes ventilateurs"
async function refreshFans() {
  const live = await readFans().catch(() => null);
  $("fans").hidden = !live?.places.length;
  if (live?.places.length) showCase(byKey(live.places), live);
}

async function rafraichir() {
  refreshFans();
  let etat;
  try {
    etat = await lireEtat();
    const dernier = histoire?.points.at(-1);
    const regle = histoire && (etat.duree !== histoire.duree || etat.intervalle !== histoire.intervalle);
    // Premier affichage, réglages changés, ou page restée en arrière-plan : tous les points se rechargent d'un coup
    if (!histoire || regle || (etat.releve && dernier && etat.t - dernier.t > 2.5 * histoire.intervalle)) histoire = await lireHistorique();
    else if (etat.releve && etat.t !== dernier?.t) histoire.points.push({ t: etat.t, ...etat.mesures });
    while (histoire.points.length && histoire.points[0].t < etat.t - histoire.duree) histoire.points.shift();
  } catch {
    etat = { etat: "deconnecte", phrase: "Je ne reçois plus rien… Relance-moi !", problemes: [], releve: null, mesures: {} };
  }
  if (demo && ETATS[demo.split("-")[0]]) etat = simuler(etat);
  const { mesures } = etat;
  afficherScene(etat, mesures);
  document.querySelector(".mesures").style.opacity = etat.releve ? "" : ".45";     // dernières valeurs connues, estompées
  if (etat.releve) afficherProgrammes(etat.programmes);
  if (etat.releve) afficherCartes(etat.releve, Object.fromEntries(etat.problemes.map((p) => [p.mesure, p.niveau])));
  if (histoire) {
    for (const tracer of courbes) tracer(histoire);
    if (etat.releve) afficherTableau(etat.releve, mesures);
    const minutes = Math.round(histoire.duree / 60);
    $("titre-min").textContent = `Min. (${minutes} min)`;
    $("titre-max").textContent = `Max. (${minutes} min)`;
  }
  setTimeout(rafraichir, (histoire?.intervalle ?? 2) * 1000);
}
rafraichir();
