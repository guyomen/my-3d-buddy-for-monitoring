// La fenêtre « Faire un audit… » : elle lance l'audit à l'ouverture et montre ce qu'il a constaté.
import { el } from "./dom.js";
import { insecable } from "./format.js";

const $ = (id) => document.getElementById(id);
const demander = (commande, details) => window.__TAURI__.core.invoke(commande, details);
const GRAVITES = { a_faire: "À faire", a_verifier: "À vérifier", correct: "Correct", illisible: "Pas lu" };
const aVoir = (c) => c.gravite === "a_faire" || c.gravite === "a_verifier";
const pluriel = (n, un, plusieurs) => `${n} ${n > 1 ? plusieurs : un}`;
let aExpliquer = false; // des points à voir, que l'IA n'a pas encore expliqués
let occupe = false, cartes = new Map(); // la carte de chaque constat à voir, pour y poser son explication

const dire = (e) => { $("erreur").textContent = String(e); };

function carte(c) {
  const ligne = (nom, texte) => el("p", {}, el("strong", { texte: insecable(`${nom} :`) }), ` ${insecable(texte)}`);
  const section = el("section", { classe: `carte constat ${c.gravite}` },
    el("h2", {}, el("span", { classe: "gravite", texte: GRAVITES[c.gravite] }), ` ${insecable(c.titre)}`),
    el("p", { texte: insecable(c.mesure) }),
    ligne("Pourquoi", c.pourquoi), ligne("Quoi faire", c.action), ligne("Risque", c.risque));
  if (c.ouvrir) {
    // « Ouvrir » seul ne dit rien à un lecteur d'écran
    const bouton = el("button", { type: "button", texte: "Ouvrir", "aria-label": `Ouvrir : ${c.titre}` });
    bouton.addEventListener("click", () => {
      dire("");
      demander("ouvrir_audit", { id: c.id }).catch(dire);
    });
    section.append(bouton);
  }
  return section;
}

// Toujours marqué : on ne doit pas le prendre pour un constat de la vigie
const ecritParIA = (texte) => el("div", { classe: "ia" },
  el("p", { classe: "mention", texte: "Écrit par une IA, qui peut se tromper" }), el("p", { texte: insecable(texte) }));

function resume(voir, pasLus) {
  if (voir) return `Audit fini : ${pluriel(voir, "chose à voir", "choses à voir")}.`;
  if (pasLus) return "Audit fini : rien à signaler, mais je n'ai pas pu tout lire.";
  return "Audit fini : rien à signaler, tout va bien !";
}

function afficher(constats) {
  const voir = constats.filter(aVoir), reste = constats.filter((c) => !aVoir(c));
  const pasLus = reste.filter((c) => c.gravite === "illisible").length, corrects = reste.length - pasLus;
  $("etat").textContent = insecable(resume(voir.length, pasLus));
  cartes = new Map(voir.map((c) => [c.id, carte(c)]));
  $("constats").replaceChildren(...cartes.values());
  $("reste").hidden = !reste.length;
  $("reste").querySelector("summary").textContent = [
    corrects && pluriel(corrects, "point correct", "points corrects"),
    pasLus && pluriel(pasLus, "point pas lu", "points pas lus"),
  ].filter(Boolean).join(", ");
  $("reste").querySelector("ul").replaceChildren(...reste.map((c) => el("li", {},
    el("strong", { texte: c.titre }), c.gravite === "illisible" ? ` (${GRAVITES.illisible.toLowerCase()})` : "", el("span", { texte: insecable(c.mesure) }))));
  return voir.length;
}

// Pas « disabled » : le clavier perdrait le bouton qu'il vient d'actionner
function bloquer(oui) {
  occupe = oui;
  for (const id of ["refaire", "expliquer"]) {
    if (oui) $(id).setAttribute("aria-disabled", "true");
    else $(id).removeAttribute("aria-disabled");
  }
}

// Redemandé à chaque audit et à chaque retour sur la fenêtre : on a pu choisir un modèle entre-temps
async function proposerIA() {
  const choisie = await demander("ia_choisie");
  $("expliquer").hidden = !(aExpliquer && choisie);
}

async function auditer() {
  if (occupe) return;
  bloquer(true);
  dire("");
  $("ia").textContent = "";
  aExpliquer = false;
  $("expliquer").hidden = $("synthese").hidden = true;
  $("etat").textContent = "Je regarde partout…";
  $("constats").replaceChildren();
  $("reste").hidden = true;
  try {
    aExpliquer = afficher(await demander("faire_audit")) > 0;
    await proposerIA();
  } catch (e) {
    $("etat").textContent = "";
    dire(e);
  }
  bloquer(false);
}

async function expliquer() {
  if (occupe) return;
  bloquer(true);
  dire("");
  $("ia").textContent = insecable("L'IA réfléchit… Cela prend environ 30 secondes.");
  try {
    const { synthese, explications } = await demander("expliquer_audit");
    const rien = synthese === null && !explications.length;
    $("ia").textContent = rien ? "L'IA n'a rien écrit d'assez sûr. Vous pouvez réessayer."
      : "L'IA a fini : remontez pour la lire.";
    // Le bouton va disparaître : le clavier garderait le doigt dans le vide
    if (!rien && document.activeElement === $("expliquer")) $("refaire").focus();
    aExpliquer = rien;
    $("expliquer").hidden = !rien;
    if (synthese !== null) {
      $("synthese").replaceChildren(ecritParIA(synthese));
      $("synthese").hidden = false;
    }
    for (const { id, texte } of explications) cartes.get(id)?.append(ecritParIA(texte));
  } catch (e) {
    $("ia").textContent = "";
    dire(e);
  }
  bloquer(false);
}

$("refaire").addEventListener("click", auditer);
$("expliquer").addEventListener("click", expliquer);
window.addEventListener("focus", () => proposerIA().catch(() => {}));
auditer();
