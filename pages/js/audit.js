// La fenêtre « Faire un audit… » : elle lance l'audit à l'ouverture et montre ce qu'il a constaté.
import { el } from "./dom.js";
import { insecable } from "./format.js";

const $ = (id) => document.getElementById(id);
const demander = (commande, details) => window.__TAURI__.core.invoke(commande, details);
const GRAVITES = { a_faire: "À faire", a_verifier: "À vérifier", correct: "Correct", illisible: "Pas lu" };
const aVoir = (c) => c.gravite === "a_faire" || c.gravite === "a_verifier";
const pluriel = (n, un, plusieurs) => `${n} ${n > 1 ? plusieurs : un}`;
let occupe = false;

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

function resume(voir, pasLus) {
  if (voir) return `Audit fini : ${pluriel(voir, "chose à voir", "choses à voir")}.`;
  if (pasLus) return "Audit fini : rien à signaler, mais je n'ai pas pu tout lire.";
  return "Audit fini : rien à signaler, tout va bien !";
}

function afficher(constats) {
  const voir = constats.filter(aVoir), reste = constats.filter((c) => !aVoir(c));
  const pasLus = reste.filter((c) => c.gravite === "illisible").length, corrects = reste.length - pasLus;
  $("etat").textContent = insecable(resume(voir.length, pasLus));
  $("constats").replaceChildren(...voir.map(carte));
  $("reste").hidden = !reste.length;
  $("reste").querySelector("summary").textContent = [
    corrects && pluriel(corrects, "point correct", "points corrects"),
    pasLus && pluriel(pasLus, "point pas lu", "points pas lus"),
  ].filter(Boolean).join(", ");
  $("reste").querySelector("ul").replaceChildren(...reste.map((c) => el("li", {},
    el("strong", { texte: c.titre }), c.gravite === "illisible" ? ` (${GRAVITES.illisible.toLowerCase()})` : "", el("span", { texte: insecable(c.mesure) }))));
}

async function auditer() {
  if (occupe) return;
  occupe = true;
  // Pas « disabled » : le clavier perdrait le bouton qu'il vient d'actionner
  $("refaire").setAttribute("aria-disabled", "true");
  dire("");
  $("etat").textContent = "Je regarde partout…";
  $("constats").replaceChildren();
  $("reste").hidden = true;
  try {
    afficher(await demander("faire_audit"));
  } catch (e) {
    $("etat").textContent = "";
    dire(e);
  }
  occupe = false;
  $("refaire").removeAttribute("aria-disabled");
}

$("refaire").addEventListener("click", auditer);
auditer();
