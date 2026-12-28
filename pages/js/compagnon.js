// Le personnage flottant de l'application de bureau : une bulle quand il y a quelque chose à dire, un clic pour les mesures.
import { degres, insecable, pourcent } from "./format.js";
import { humeurDe } from "./humeurs.js";
import { creerPersonnage } from "./personnage.js";
import { lireEtat } from "./source.js";

const { core: { invoke }, event: { listen } } = window.__TAURI__;
const BAVARDAGE = { tranquille: 5, occupe: 5, repos: 0, attention: 15, alerte: Infinity, deconnecte: 15 };   // secondes de bulle
const SEUIL_GLISSER = 4, LIGNES = 64, COLONNES = 92;             // de la silhouette ; un dessin est carré, un modèle 3D est plus large
const $ = (id) => document.getElementById(id);

const reglages = await invoke("reglages");
const personnage = creerPersonnage($("personnage"), humeurDe(await invoke("etat")));

// ---------------------------------------------------------------- la bulle
let etat = null, sujet = null, finBulle = 0, survol = false, annonce = null, excuse = null, plafond = 0;

function afficherBulle() {
  const erreur = personnage.erreur ?? (reglages.erreur && performance.now() < 20000 ? `config.toml : ${reglages.erreur}` : null);
  $("bulle").hidden = !erreur && (!etat || !(survol || performance.now() < finBulle));
  if (excuse && performance.now() > excuse.fin) excuse = null;
  if (annonce && performance.now() > annonce.fin) annonce = null;
  const dit = annonce ?? excuse;
  if (dit && !erreur) $("bulle").hidden = false;
  $("phrase").textContent = insecable(erreur ?? dit?.texte ?? etat?.phrase ?? "");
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

async function rafraichir() {
  etat = await invoke("etat");
  const nouveau = etat.personnage + etat.etat + (etat.problemes[0]?.mesure ?? "");
  if (nouveau !== sujet) {
    sujet = nouveau;
    finBulle = performance.now() + BAVARDAGE[etat.etat] * 1000;
    excuse = null;                             // ce qui arrive au PC passe avant les bêtises
    if (etat.etat === "alerte") annonce = null;
    reinitialiserSilhouette();
  }
  personnage.changer(humeurDe(etat));
  afficherBulle();
}
setInterval(rafraichir, 1000);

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
listen("geste", (e) => personnage.conduire(e.payload));
listen("excuse", (e) => { excuse = { texte: e.payload, fin: performance.now() + 4000 }; afficherBulle(); });
listen("annonce", (e) => { const [texte, duree] = e.payload; annonce = { texte, fin: performance.now() + duree * 1000 }; personnage.saluer(); afficherBulle(); });
listen("plafond", (e) => { plafond = e.payload; afficherBulle(); });
listen("survol", (e) => { survol = e.payload; afficherBulle(); });
addEventListener("contextmenu", (e) => { e.preventDefault(); invoke("menu"); });
let appui = null;
addEventListener("pointerdown", (e) => { if (e.button === 0 && e.target.localName === "canvas") appui = [e.screenX, e.screenY]; });
addEventListener("pointermove", (e) => {
  if (appui && Math.hypot(e.screenX - appui[0], e.screenY - appui[1]) > SEUIL_GLISSER) { appui = null; personnage.porter(); invoke("deplacer"); }
});
addEventListener("pointerup", () => { if (appui) invoke("mesures"); appui = null; });

await rafraichir();
envoyerSilhouette();
