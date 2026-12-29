// La page du téléphone, servie par telephone.rs : l'état du PC, et de quoi faire parler la vigie.
import { creerCartes } from "./cartes.js";
import { el } from "./dom.js";
import { insecable } from "./format.js";
import { ETATS, NOMS, humeurDe, valeurDe } from "./humeurs.js";
import { creerPersonnage } from "./personnage.js";

const $ = (id) => document.getElementById(id);
// Les mêmes que dans annonces.rs, sans les bêtises
const ACTIONS = {
  dire: "Dire, simplement",
  saluer: "Coucou de la main",
  reprimander: "Doigt accusateur",
  bouder: "Bouder",
  applaudir: "Applaudir",
  approuver: "Pouce levé",
  feter: "Faire la fête",
  sauter: "Sauter de joie",
  danser: "Danser",
  disco: "Danser le disco",
  chanter: "Chanter au micro",
  poireau: "Faire tourner un poireau",
  tourner: "Tourner sur soi-même",
  douter: "Hausser les épaules",
  reflechir: "Réfléchir",
  etirer: "S'étirer",
  paniquer: "Paniquer",
  courir: "Courir sur place",
};
const INTERVALLE = 2000, PATIENCE = 6000;                       // millisecondes

// Le code reste dans l'adresse : ajoutée à l'écran d'accueil, la page le garde
const memoire = { lire(cle) { try { return localStorage.getItem(cle) ?? ""; } catch { return ""; } }, garder(cle, valeur) { try { localStorage.setItem(cle, valeur); } catch { /* navigation privée */ } } };
const code = () => location.hash.slice(1);

const personnage = creerPersonnage($("personnage"));
const afficherCartes = creerCartes($("cartes"));
let affiches = "", minuterie = 0, onglet = "discussion";

/** L'état du PC. Une panne porte { statut } si la vigie a répondu. */
async function demander(chemin, corps) {
  const reponse = await fetch(chemin, {
    method: corps ? "POST" : "GET", headers: { "X-Vigie": code() }, body: corps && JSON.stringify(corps), signal: AbortSignal.timeout(PATIENCE),
  });
  const recu = await reponse.json();
  if (!reponse.ok) throw Object.assign(new Error(recu.erreur), { statut: reponse.status });
  return recu;
}

// ---------------------------------------------------------------- les onglets
const ONGLETS = ["discussion", "stats"];
const enBas = () => { $("messages").scrollTop = $("messages").scrollHeight; };

/** relie : sans le bon code, il n'y a rien à montrer. */
function montrerOnglets(relie = true) {
  const arrive = relie && $(onglet).hidden;
  $("onglets").hidden = !relie;
  for (const nom of ONGLETS) {
    $(nom).hidden = !relie || nom !== onglet;
    $(`onglet-${nom}`).setAttribute("aria-selected", nom === onglet);
    $(`onglet-${nom}`).tabIndex = nom === onglet ? 0 : -1;
  }
  if (arrive) enBas();                                           // caché, il ne pouvait pas défiler
}
for (const nom of ONGLETS) $(`onglet-${nom}`).addEventListener("click", () => { onglet = nom; montrerOnglets(); });
$("onglets").addEventListener("keydown", (e) => {
  if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
  onglet = ONGLETS.find((nom) => nom !== onglet);
  montrerOnglets();
  $(`onglet-${onglet}`).focus();
});

// ---------------------------------------------------------------- l'affichage
const heure = (t) => new Date(t * 1000).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });

function decrire(m) {
  if (m.du_pc) return `Réponse du PC, ${heure(m.t)}`;
  return [m.nom, heure(m.t), m.dit ? "✓ dit sur le PC" : "en attente…"].filter(Boolean).join(" · ");
}

function afficherMessages(messages) {
  const nouveaux = JSON.stringify(messages);
  if (nouveaux === affiches) return;
  affiches = nouveaux;
  $("messages").replaceChildren(...messages.map((m) => el("li", { classe: m.du_pc ? "du-pc" : "" },
    el("span", { texte: insecable(m.texte || ACTIONS[m.action] || "") }), el("small", { texte: decrire(m) }))));
  enBas();
}

function afficher(etat) {
  const [nom, signe, niveau] = ETATS[etat.etat];
  $("phrase").textContent = insecable(etat.phrase);
  $("etat").className = `etat niveau-${niveau}`;
  $("etat").querySelector(".pastille").textContent = signe;
  $("etat").querySelector(".nom").textContent = nom;
  $("alertes").replaceChildren(...etat.problemes.map((p) => el("li", { classe: `niveau-${p.niveau}` },
    el("span", { classe: "pastille", texte: "!", "aria-hidden": "true" }), el("span", { texte: NOMS[p.mesure][0] }), el("strong", { texte: valeurDe(p, etat.mesures) }))));
  personnage.changer(humeurDe(etat));
  $("cartes").classList.toggle("vieilles", !etat.releve);        // dernières valeurs connues, estompées
  if (etat.releve) afficherCartes(etat.releve, Object.fromEntries(etat.problemes.map((p) => [p.mesure, p.niveau])));
  if (etat.messages) { afficherMessages(etat.messages); montrerOnglets(); }
}

function afficherPanne(panne) {
  const refuse = panne.statut === 401;
  const phrase = refuse ? "Je ne te connais pas encore ! Sur le PC : clic droit sur moi, « Téléphone… », et scanne le QR code."
    : "Je ne trouve plus le PC. Il est allumé, et sur le même wifi ?";
  if (refuse) montrerOnglets(false);
  afficher({ etat: "deconnecte", phrase, problemes: [], releve: null, mesures: {} });
  $("etat").querySelector(".nom").textContent = refuse ? "Téléphone non relié" : "PC introuvable";
}

async function rafraichir() {
  clearTimeout(minuterie);
  if (document.hidden) return;                                   // dans la poche, on ne demande rien
  try { afficher(await demander("api/etat")); } catch (panne) { afficherPanne(panne); }
  clearTimeout(minuterie);                                       // un envoi a pu en lancer une autre entre-temps
  minuterie = setTimeout(rafraichir, INTERVALLE);
}
document.addEventListener("visibilitychange", rafraichir);
addEventListener("hashchange", rafraichir);                      // un nouveau code, dans la même page

// ---------------------------------------------------------------- l'envoi
$("action").append(...Object.entries(ACTIONS).map(([cle, nom]) => el("option", { value: cle, texte: nom })));
$("nom").value = memoire.lire("nom");
$("nom").addEventListener("change", () => memoire.garder("nom", $("nom").value.trim()));

$("texte").addEventListener("keydown", (e) => {
  if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); $("envoi").requestSubmit(); }
});
$("envoi").addEventListener("submit", async (e) => {
  e.preventDefault();
  const bouton = $("envoi").querySelector("[type=submit]");
  if (bouton.disabled) return;
  bouton.disabled = true;
  $("erreur").textContent = "";
  try {
    afficher(await demander("api/message", { nom: $("nom").value.trim(), texte: $("texte").value.trim(), action: $("action").value }));
    $("texte").value = "";
    $("action").value = "dire";
  } catch (panne) {
    $("erreur").textContent = panne.statut ? panne.message : "Le PC n'a pas répondu. Regarde si le message est arrivé avant de le renvoyer.";
  }
  bouton.disabled = false;
});

rafraichir();
