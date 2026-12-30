// Le personnage flottant de l'application de bureau : une bulle quand il y a quelque chose à dire, un clic pour les mesures.
import { creerBulle } from "./bulle.js";
import { creerCaresse } from "./caresse.js";
import { creerDanse } from "./danse.js";
import { humeurDe } from "./humeurs.js";
import { creerPersonnage } from "./personnage.js";
import { suivreSilhouette } from "./silhouette.js";
import { parler, signaler } from "./sons.js";

const { core: { invoke }, event: { listen } } = window.__TAURI__;
const BAVARDAGE = { tranquille: 5, occupe: 5, repos: 0, attention: 15, alerte: Infinity, deconnecte: 15 };   // secondes de bulle
const SEUIL_GLISSER = 4;                                         // pixels : en dessous, c'est un clic
const CALINS = ["Hihi, ça chatouille !", "Oh, merci ! ♥", "Encore, encore !", "J'adore ça ♪", "Tu me gâtes !"];
const REVEILS = ["Hein ? Je ne dormais pas !", "Mmh… oh, coucou !", "Je me reposais juste les yeux !", "Oh, quelle belle sieste !"];
const COLERES = ["On arrête !", "Qu'est-ce que j'ai fait de mal pour mériter cela ?", "Aïe ! Ça fait mal !", "Hé ! Je ne suis pas un ballon !", "Mon pauvre nez…", "Non mais, ça ne va pas ?"];
const DUREE_COLERE = 5000, REMISE = 450;                         // REMISE : le temps de se remettre de sa chute
const GRAVITE = { attention: 1, alerte: 2 }, REPIT = 5 * 60000;  // REPIT : le même problème, qui va et vient, ne sonne pas à chaque fois
const DUREE_CALIN = 3500, DUREE_REVEIL = 30000, REPOS_POSEE = 800, DUREE_EXCUSE = 4000, DUREE_ERREUR = 20000;       // millisecondes
const DUREE_ACTION = 7;                                          // secondes, pour un message du téléphone

const personnage = creerPersonnage(document.getElementById("personnage"), humeurDe(await invoke("etat")));
const bulle = creerBulle(), silhouette = suivreSilhouette(personnage);
const danse = creerDanse(personnage, (numero) => invoke("danse_finie", { numero }), (texte) => { bulle.dire("annonce", texte, DUREE_ERREUR); afficherBulle(); });

let etat = null, sujet = null;
let reveil = 0, phraseReveil = "";                               // reveil : jusqu'à quand une caresse la tient hors de sa sieste

function afficherBulle() {
  const erreur = personnage.erreur ?? (etat?.erreur && performance.now() < DUREE_ERREUR ? `config.toml : ${etat.erreur}` : null);
  // Réveillée, elle ne répète pas qu'elle dort
  bulle.afficher(etat, performance.now() < reveil ? phraseReveil : etat?.phrase, erreur);
}

/** Ce que le personnage joue : l'humeur du PC, sauf si on vient de la tirer de sa sieste. */
function jouee() {
  return { ...humeurDe(performance.now() < reveil ? { ...etat, etat: "tranquille" } : etat), tete: etat.tete };
}

// ---------------------------------------------------------------- les sons
/** Elle se tait pendant un jeu en plein écran : seuls les minuteurs et les alertes sonnent encore. */
function babiller(texte, retard) { if (etat && !etat.jeu) personnage.parler(parler(texte, etat.personnage, etat.sons, retard)); }

const sonnes = new Map();                      // quand chaque problème a sonné
let grave = 0, probleme = "";
function sonnerProbleme() {
  const gravite = GRAVITE[etat.etat] ?? 0, cle = etat.etat + (etat.problemes[0]?.mesure ?? ""), maintenant = performance.now();
  const pire = gravite && cle !== probleme && gravite >= grave;             // redescendre d'une alerte ne sonne pas
  [grave, probleme] = [gravite, cle];
  if (!pire || etat.cachee || (etat.jeu && gravite < 2) || maintenant - (sonnes.get(cle) ?? -Infinity) < REPIT) return;
  sonnes.set(cle, maintenant);
  babiller(etat.phrase, signaler(etat.etat, etat.sons));
}

async function rafraichir() {
  etat = await invoke("etat");
  sonnerProbleme();
  const nouveau = etat.personnage + etat.tete + etat.etat + (etat.problemes[0]?.mesure ?? "");
  const nouveauSujet = nouveau !== sujet;
  if (nouveauSujet) {
    sujet = nouveau;
    bulle.bavarder(BAVARDAGE[etat.etat] * 1000);
    bulle.taire("excuse", "calin");             // ce qui arrive au PC passe avant les bêtises et les câlins
    if (etat.etat === "alerte") bulle.taire("annonce");
    silhouette.oublier();
  }
  // Un jeu, une vigie cachée ou un problème grave : on arrête la musique
  const interrompue = etat.danse && (etat.jeu || etat.cachee || (nouveauSujet && etat.etat === "alerte"));
  if (interrompue) invoke("danse_finie", { numero: etat.danse.numero });
  danse.suivre(interrompue ? null : etat.danse, etat.sons);
  if (etat.etat !== "repos") reveil = 0;
  personnage.changer(jouee());
  afficherBulle();
}
setInterval(rafraichir, 1000);

// ---------------------------------------------------------------- les caresses
const auHasard = (liste) => liste[Math.floor(Math.random() * liste.length)];
let caresse = creerCaresse(), bouge = false, posee = 0;         // posee : à partir de quand une caresse compte

// Lancée contre un bord, sa fenêtre passe et repasse sous la souris : ce n'est pas une caresse
function remuer(enCours) {
  bouge = enCours;
  posee = performance.now() + REPOS_POSEE;
  caresse = creerCaresse();
}

function caresser(x, y) {
  const dort = etat.etat === "repos" && performance.now() >= reveil;
  if (etat.etat === "repos") reveil = performance.now() + DUREE_REVEIL;
  const texte = auHasard(dort ? REVEILS : CALINS);
  if (dort) phraseReveil = texte;
  bulle.dire("calin", texte, DUREE_CALIN);
  personnage.changer(jouee());
  if (!dort) personnage.caresser();              // au réveil, elle s'étire : c'est le changement d'humeur qui le fait
  envoyerCoeurs(x, y);
  babiller(texte);
  afficherBulle();
}

// Des éléments à part, pas des pixels du personnage : ils n'entrent pas dans la silhouette et laissent passer les clics
function envoyerCoeurs(x, y) {
  for (const [i, ecart] of [-16, 4, 18].entries()) {
    const coeur = document.createElement("span");
    coeur.className = "coeur";
    coeur.textContent = "♥";
    coeur.setAttribute("aria-hidden", "true");
    Object.assign(coeur.style, { left: `${x + ecart}px`, top: `${y - 20}px`, animationDelay: `${i * 0.18}s` });
    coeur.addEventListener("animationend", () => coeur.remove());
    document.body.append(coeur);
  }
}

// ---------------------------------------------------------------- la souris
listen("souris", (e) => personnage.regarder(...e.payload));
listen("geste", (e) => { remuer(Boolean(e.payload.geste)); personnage.conduire(e.payload); });
listen("excuse", (e) => { bulle.dire("excuse", e.payload, DUREE_EXCUSE); babiller(e.payload); afficherBulle(); });
// Lancée contre un bord, elle proteste en retombant
listen("fachee", () => setTimeout(() => {
  if (tenue || etat?.etat === "alerte") return;
  const texte = auHasard(COLERES);
  bulle.dire("excuse", texte, DUREE_COLERE);
  personnage.agir(auHasard(["reprimande", "boude"]), DUREE_COLERE / 1000);
  babiller(texte);
  afficherBulle();
}, REMISE));
listen("annonce", (e) => {
  const [texte, duree, action, sonne, reponses] = e.payload, retard = sonne ? signaler("minuteur", etat?.sons) : 0;
  if (texte) { bulle.dire("annonce", texte, duree * 1000, reponses); babiller(texte, retard); }
  if (action) personnage.agir(action, reponses ? DUREE_ACTION : duree);        // la bulle d'un message reste plus longtemps
  else if (action === null) personnage.saluer();              // vide : « --action dire », rien de spécial
  afficherBulle();
});
listen("repondu", () => { bulle.taire("annonce"); afficherBulle(); });
for (const bouton of document.querySelectorAll("#reponses button")) bouton.addEventListener("click", () => invoke("repondre", { texte: bouton.textContent }));
listen("plafond", (e) => { bulle.plafond = e.payload; afficherBulle(); });
listen("survol", (e) => { bulle.survol = e.payload; afficherBulle(); });
addEventListener("contextmenu", (e) => { e.preventDefault(); invoke("menu"); });
let appui = null, tenue = false;
function lacher() {
  if (!tenue) return;
  tenue = false;
  remuer(bouge);
  invoke("lacher");
}
addEventListener("pointerdown", (e) => { if (e.button === 0 && e.target.localName === "canvas") appui = [e.screenX, e.screenY]; });
addEventListener("pointermove", (e) => {
  if (!e.buttons) lacher();                    // relâchée sans qu'on nous l'ait dit
  const calme = !e.buttons && !bouge && performance.now() > posee && etat && etat.etat !== "alerte";
  // screenX : une fenêtre qui avance sous une souris immobile ne la caresse pas
  if (calme && e.target.localName === "canvas" && caresse(e.screenX, e.screenY, performance.now())) caresser(e.clientX, e.clientY);
  if (appui && Math.hypot(e.screenX - appui[0], e.screenY - appui[1]) > SEUIL_GLISSER) {
    appui = null;
    tenue = true;
    personnage.porter();
    invoke("deplacer");
  }
});
addEventListener("pointerup", () => { lacher(); if (appui) invoke("mesures"); appui = null; });

await rafraichir();
silhouette.envoyer();
