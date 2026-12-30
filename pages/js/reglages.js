// La fenêtre des réglages : remplit les champs avec config.toml, puis demande à l'application de l'enregistrer.
import { el } from "./dom.js";
import { degres, go } from "./format.js";
import { NOMS } from "./humeurs.js";
import { parler, signaler } from "./sons.js";

const $ = (id) => document.getElementById(id);
const demander = (commande, details) => window.__TAURI__.core.invoke(commande, details);

// Les champs « section-clé » ; les seuils, eux, sont créés d'après les mesures reçues.
const SECTIONS = { led: ["active", "adresse", "intensite"], annonces: ["bilan", "nouvelle_version", "pause"],
  sons: ["signaux", "voix", "volume"],
  capteurs: ["url", "intervalle", "historique"], ia: ["modele"] };
let origine = null;
let mesures = [];
// Un <select> n'en a pas : la valeur lue dans config.toml, comme pour les autres champs
$("ia-modele").defaultValue = "";

function creerSeuils(seuils) {
  mesures = seuils.map((s) => s.mesure);
  $("seuils").replaceChildren(...mesures.map((mesure) => {
    const [nom, format] = NOMS[mesure], unite = format === degres ? "°C" : "%";
    const cellule = (niveau, titre) => el("td", {}, el("label", {},
      el("span", { classe: "cache", texte: `${nom}, ${titre}, en ${unite}` }),
      el("input", { type: "number", step: "any", id: `${mesure}-${niveau}` }),
      el("span", { texte: unite, "aria-hidden": "true" })));
    return el("tr", {}, el("th", { scope: "row", texte: nom }),
      cellule("attention", "attention"), cellule("alerte", "alerte"));
  }));
}

function champs(valeurs) {
  return [
    ...valeurs.seuils.flatMap((s) => [[$(`${s.mesure}-attention`), s.attention], [$(`${s.mesure}-alerte`), s.alerte]]),
    ...Object.entries(SECTIONS).flatMap(([section, cles]) =>
      cles.map((cle) => [$(`${section}-${cle}`), valeurs[section][cle]])),
  ];
}

// La liste des modèles : « Aucune », ceux d'Ollama, et toujours le choisi et l'enregistré, même introuvables
function proposer(modeles, voulu = $("ia-modele").value) {
  const liste = $("ia-modele");
  const absents = new Set([liste.defaultValue, voulu].filter((nom) => nom && !modeles.some((m) => m.nom === nom)));
  const choix = [["", "Aucune"], ...[...absents].map((nom) => [nom, nom]), ...modeles.map((m) => [m.nom, `${m.nom} (${go(m.go)})`])];
  // Inchangée, on n'y touche pas : elle se refermerait sous la souris
  if (choix.join("\n") !== [...liste.options].map((o) => [o.value, o.textContent]).join("\n")) {
    liste.replaceChildren(...choix.map(([value, texte]) => el("option", { value, texte })));
  }
  liste.value = voulu;
}

let presents = [];
// Ollama fermé : on garde ce qu'on avait
const lister = () => demander("modeles_ia").then((modeles) => { presents = modeles; proposer(presents); }, () => {});

// `lues` : les valeurs viennent du fichier. Un champ que l'utilisateur a déjà modifié garde alors sa saisie.
function remplir(valeurs, lues) {
  for (const [champ, valeur] of champs(valeurs)) {
    const [actuelle, reference, cle] = champ.type === "checkbox" ? ["checked", "defaultChecked", Boolean(valeur)]
      : ["value", "defaultValue", String(valeur ?? "")];
    const intact = champ[actuelle] === champ[reference] && !champ.validity.badInput;
    if (lues) champ[reference] = cle;
    if (!lues || intact) {
      // Une liste ne peut prendre qu'une valeur qu'elle propose
      if (champ.id === "ia-modele") proposer(presents, cle);
      else champ[actuelle] = cle;
    } else if (champ.id === "ia-modele") proposer(presents); // le nouveau modèle du fichier, sans perdre la saisie
  }
}

async function charger() {
  const fiche = await demander("lire_reglages");
  if (!origine) creerSeuils(fiche.valeurs.seuils);
  origine = fiche.origine;
  remplir(fiche.valeurs, true);
  dire(fiche.erreur ? `config.toml contient une erreur, à corriger avant d'enregistrer :\n${fiche.erreur}` : "", true);
}

function dire(texte, erreur = false) {
  $("erreur").textContent = erreur ? texte : "";
  $("message").textContent = erreur ? "" : texte;
}

// null : champ vide. Une saisie qui n'est pas un nombre ne doit pas passer pour un champ vide.
function nombre(id, obligatoire = false) {
  const champ = $(id);
  if (champ.validity.badInput || (obligatoire && champ.value === "")) {
    champ.focus();
    // Pour un seuil, le libellé est suivi de son unité : on ne garde que le nom
    const libelle = champ.labels[0].firstElementChild ?? champ.labels[0];
    throw `${libelle.textContent} : un nombre est attendu.`;
  }
  return champ.value === "" ? null : champ.valueAsNumber;
}

const sons = () => ({ signaux: $("sons-signaux").checked, voix: $("sons-voix").checked, volume: $("sons-volume").valueAsNumber });
const led = () => ({ adresse: $("led-adresse").value.trim(), intensite: nombre("led-intensite", true) });

function saisie() {
  return {
    seuils: mesures.map((mesure) =>
      ({ mesure, attention: nombre(`${mesure}-attention`), alerte: nombre(`${mesure}-alerte`) })),
    led: { active: $("led-active").checked, ...led() },
    annonces: { bilan: $("annonces-bilan").checked, nouvelle_version: $("annonces-nouvelle_version").checked,
      pause: nombre("annonces-pause", true) },
    sons: sons(),
    capteurs: { url: $("capteurs-url").value.trim(), intervalle: nombre("capteurs-intervalle", true),
      historique: nombre("capteurs-historique", true) },
    ia: { modele: $("ia-modele").value },
  };
}

$("reglages").addEventListener("submit", async (e) => {
  e.preventDefault();
  dire("");
  try {
    const valeurs = saisie();
    await demander("enregistrer_reglages", { saisie: valeurs });
    for (const [champ] of champs(valeurs)) {
      champ.defaultValue = champ.value;
      champ.defaultChecked = champ.checked;
    }
    await charger();
    dire("C'est enregistré, et déjà appliqué.");
  } catch (erreur) {
    dire(String(erreur), true);
  }
});
$("reglages").addEventListener("input", () => dire(""));

$("origine").addEventListener("click", () => {
  if (!origine) return;
  remplir(origine, false);
  dire("Voici les valeurs d'origine. « Enregistrer » pour les garder.");
});

$("ouvrir").addEventListener("click", () => demander("ouvrir_config").catch((e) => dire(String(e), true)));

$("tester").addEventListener("click", async () => {
  $("tester").disabled = true;
  try {
    const essai = led();
    $("essai").textContent = "J'essaie…";
    await demander("tester_led", essai);
    $("essai").textContent = "La station a répondu, et la LED a clignoté.";
  } catch (erreur) {
    $("essai").textContent = String(erreur);
  }
  $("tester").disabled = false;
});

// Avec les réglages affichés, même pas encore enregistrés
$("ecouter").addEventListener("click", async () => {
  const essai = sons(), { personnage } = await demander("etat");
  $("ecoute").textContent = essai.volume && (essai.signaux || essai.voix) ? "" : "Tout est coupé : je me tais.";
  parler("Coucou ! C'est moi, tu m'entends bien ?", personnage, essai, signaler("minuteur", essai));
});

// Le fichier a pu être modifié dans le Bloc-notes entre-temps
// Ollama a pu être ouvert entre-temps
window.addEventListener("focus", () => { if (origine) charger().catch((e) => dire(String(e), true)); lister(); });
charger().catch((e) => dire(String(e), true));
lister();
