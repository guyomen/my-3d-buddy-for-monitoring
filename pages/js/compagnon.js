// Le personnage flottant de l'application de bureau : une bulle quand il y a quelque chose à dire, un clic pour les mesures.
import { creerCaresse } from "./caresse.js";
import { degres, insecable, pourcent } from "./format.js";
import { humeurDe } from "./humeurs.js";
import { creerPersonnage } from "./personnage.js";
import { parler, signaler } from "./sons.js";
import { lireEtat } from "./source.js";

const { core: { invoke }, event: { listen } } = window.__TAURI__;
const BAVARDAGE = { tranquille: 5, occupe: 5, repos: 0, attention: 15, alerte: Infinity, deconnecte: 15 };   // secondes de bulle
const SEUIL_GLISSER = 4, LIGNES = 64, COLONNES = 112;            // de la silhouette ; un dessin est carré, un modèle 3D est plus large
const CALINS = ["Hihi, ça chatouille !", "Oh, merci ! ♥", "Encore, encore !", "J'adore ça ♪", "Tu me gâtes !"];
const REVEILS = ["Hein ? Je ne dormais pas !", "Mmh… oh, coucou !", "Je me reposais juste les yeux !", "Oh, quelle belle sieste !"];
const COLERES = ["On arrête !", "Qu'est-ce que j'ai fait de mal pour mériter cela ?", "Aïe ! Ça fait mal !", "Hé ! Je ne suis pas un ballon !", "Mon pauvre nez…", "Non mais, ça ne va pas ?"];
const DUREE_COLERE = 5000, REMISE = 450;                         // REMISE : le temps de se remettre de sa chute
const GRAVITE = { attention: 1, alerte: 2 }, REPIT = 5 * 60000;  // REPIT : le même problème, qui va et vient, ne sonne pas à chaque fois
const DUREE_CALIN = 3500, DUREE_REVEIL = 30000, REPOS_POSEE = 800;                  // millisecondes
const $ = (id) => document.getElementById(id);

const reglages = await invoke("reglages");
const personnage = creerPersonnage($("personnage"), humeurDe(await invoke("etat")));

// ---------------------------------------------------------------- la bulle
let etat = null, sujet = null, finBulle = 0, survol = false, annonce = null, excuse = null, plafond = 0;
let calin = null, reveil = 0, phraseReveil = "";                // reveil : jusqu'à quand une caresse la tient hors de sa sieste

function afficherBulle() {
  const erreur = personnage.erreur ?? (reglages.erreur && performance.now() < 20000 ? `config.toml : ${reglages.erreur}` : null);
  $("bulle").hidden = !erreur && (!etat || !(survol || performance.now() < finBulle));
  if (excuse && performance.now() > excuse.fin) excuse = null;
  if (annonce && performance.now() > annonce.fin) annonce = null;
  if (calin && performance.now() > calin.fin) calin = null;
  const dit = annonce ?? excuse ?? calin;
  if (dit && !erreur) $("bulle").hidden = false;
  // Réveillée, elle ne répète pas qu'elle dort
  const phrase = performance.now() < reveil ? phraseReveil : etat?.phrase;
  $("phrase").textContent = insecable(erreur ?? dit?.texte ?? phrase ?? "");
  $("gourmands").hidden = Boolean(erreur ?? dit) || !etat?.gourmands;
  $("gourmands").textContent = insecable(`Surtout : ${etat?.gourmands}.`);
  $("resume").hidden = !survol || !etat?.releve;
  if (etat?.releve) {
    const { cpu_temperature: cpu, gpu_temperature: gpu, ram } = etat.mesures;
    $("resume").textContent = `CPU ${degres(cpu)} · GPU ${degres(gpu)} · RAM ${pourcent(ram)}`;
  }
  // Perchée tout en haut de l'écran, le haut de sa fenêtre dépasse : la bulle descend, quitte à cacher un peu ses cheveux
  $("bulle").style.translate = `0 ${Math.max(0, plafond + 4 - $("bulle").offsetTop)}px`;
}

/** Ce que le personnage joue : l'humeur du PC, sauf si on vient de la tirer de sa sieste. */
function jouee() {
  return { ...humeurDe(performance.now() < reveil ? { ...etat, etat: "tranquille" } : etat), tete: etat.tete };
}

// ---------------------------------------------------------------- les sons
/** Elle se tait pendant un jeu en plein écran : seuls les minuteurs et les alertes sonnent encore. */
function babiller(texte, retard) { if (etat && !etat.jeu) parler(texte, etat.personnage, etat.sons, retard); }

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
  if (nouveau !== sujet) {
    sujet = nouveau;
    finBulle = performance.now() + BAVARDAGE[etat.etat] * 1000;
    excuse = calin = null;                     // ce qui arrive au PC passe avant les bêtises et les câlins
    if (etat.etat === "alerte") annonce = null;
    reinitialiserSilhouette();
  }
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
  calin = { texte, fin: performance.now() + DUREE_CALIN };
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

// ---------------------------------------------------------------- la silhouette
// Windows demande où sont les pixels du personnage : ailleurs, les clics vont à la fenêtre du dessous. On additionne les
// images des dernières secondes, pour qu'un bras qui bouge reste attrapable.
const loupe = new OffscreenCanvas(COLONNES, LIGNES).getContext("2d", { willReadFrequently: true });
const vide = () => new Uint8Array(COLONNES * LIGNES);
let plein = vide(), avant = vide(), envoyee = "";

function reinitialiserSilhouette() { plein = vide(); avant = vide(); }
setInterval(() => { avant = plein; plein = vide(); }, 3000);

// Par où la promenade pose un modèle 3D sur une fenêtre. Un dessin n'en a pas : tout à zéro.
let reperesEnvoyes = "";
function envoyerReperes(y, hauteur) {
  const r = personnage.reperes(), px = (part) => (r ? Math.round((y + hauteur * (1 - part)) * 10) / 10 : 0);
  const reperes = { pieds: px(r?.pieds), siege: px(r?.siege), prise: px(r?.prise), tete: px(r?.tete), allure: Math.round(hauteur * (r?.allure ?? 0) * 10) / 10 }, texte = JSON.stringify(reperes);
  if (texte !== reperesEnvoyes) { reperesEnvoyes = texte; invoke("reperes", { reperes }); }
}

function envoyerSilhouette() {
  const toile = personnage.image(), { x, y, width, height } = toile.getBoundingClientRect();
  if (!width) return;                          // un modèle 3D se prépare
  envoyerReperes(y, height);
  const cellule = height / LIGNES;
  loupe.clearRect(0, 0, COLONNES, LIGNES);
  loupe.drawImage(toile, 0, 0, width / cellule, LIGNES);
  const { data } = loupe.getImageData(0, 0, COLONNES, LIGNES);
  for (let i = 0; i < plein.length; i++) if (data[4 * i + 3] > 40) plein[i] = 1;
  const vus = plein.map((p, i) => p | avant[i]);
  const message = { x, y, cellule, lignes: Array.from({ length: LIGNES }, (_, j) => vus.subarray(j * COLONNES, (j + 1) * COLONNES).join("")) };
  const texte = JSON.stringify(message);
  if (texte !== envoyee) { envoyee = texte; invoke("silhouette", { masque: message }); }
}
setInterval(envoyerSilhouette, 250);

// ---------------------------------------------------------------- la souris
listen("souris", (e) => personnage.regarder(...e.payload));
listen("geste", (e) => { remuer(Boolean(e.payload.geste)); personnage.conduire(e.payload); });
listen("excuse", (e) => { excuse = { texte: e.payload, fin: performance.now() + 4000 }; babiller(e.payload); afficherBulle(); });
// Lancée contre un bord, elle proteste en retombant
listen("fachee", () => setTimeout(() => {
  if (tenue || etat?.etat === "alerte") return;
  excuse = { texte: auHasard(COLERES), fin: performance.now() + DUREE_COLERE };
  personnage.agir(auHasard(["reprimande", "boude"]), DUREE_COLERE / 1000);
  babiller(excuse.texte);
  afficherBulle();
}, REMISE));
listen("annonce", (e) => {
  const [texte, duree, action, sonne] = e.payload, retard = sonne ? signaler("minuteur", etat?.sons) : 0;
  if (texte) { annonce = { texte, fin: performance.now() + duree * 1000 }; babiller(texte, retard); }
  if (action) personnage.agir(action, duree);
  else if (action === null) personnage.saluer();              // vide : « --action dire », rien de spécial
  afficherBulle();
});
listen("plafond", (e) => { plafond = e.payload; afficherBulle(); });
listen("survol", (e) => { survol = e.payload; afficherBulle(); });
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
  // screenX : une fenêtre qui avance sous une souris immobile ne la caresse pas
  if (!e.buttons && !bouge && performance.now() > posee && e.target.localName === "canvas" && etat && etat.etat !== "alerte" && caresse(e.screenX, e.screenY, performance.now())) {
    caresser(e.clientX, e.clientY);
  }
  if (appui && Math.hypot(e.screenX - appui[0], e.screenY - appui[1]) > SEUIL_GLISSER) { appui = null; tenue = true; personnage.porter(); invoke("deplacer"); }
});
addEventListener("pointerup", () => { lacher(); if (appui) invoke("mesures"); appui = null; });

await rafraichir();
envoyerSilhouette();
