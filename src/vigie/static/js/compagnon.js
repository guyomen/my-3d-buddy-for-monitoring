// Le personnage flottant de l'application de bureau : une bulle quand il y a quelque chose à dire, un clic pour les mesures.
import { degres, insecable, pourcent } from "./format.js";
import { humeurDe } from "./humeurs.js";
import { creerPersonnage } from "./personnage.js";
import { lireEtat } from "./source.js";

const { core: { invoke }, event: { listen } } = window.__TAURI__;
const BAVARDAGE = { tranquille: 5, occupe: 5, repos: 0, attention: 15, alerte: Infinity, deconnecte: 15 };   // secondes de bulle
const SEUIL_GLISSER = 4, GRILLE = 64;
const $ = (id) => document.getElementById(id);
const toile = $("personnage");

const reglages = await invoke("reglages");
toile.style.width = toile.style.height = `${64 * reglages.taille}px`;
const personnage = creerPersonnage(toile, humeurDe(await invoke("etat")));

// ---------------------------------------------------------------- la bulle
let etat = null, sujet = null, finBulle = 0, survol = false;

function afficherBulle() {
  const erreur = reglages.erreur && performance.now() < 20000 ? `config.toml : ${reglages.erreur}` : null;
  $("bulle").hidden = !erreur && (!etat || !(survol || performance.now() < finBulle));
  $("phrase").textContent = insecable(erreur ?? etat?.phrase ?? "");
  $("gourmands").hidden = Boolean(erreur) || !etat?.gourmands;
  $("gourmands").textContent = insecable(`Surtout : ${etat?.gourmands}.`);
  $("resume").hidden = !survol || !etat?.releve;
  if (etat?.releve) {
    const { cpu_temperature: cpu, gpu_temperature: gpu, ram } = etat.mesures;
    $("resume").textContent = `CPU ${degres(cpu)} · GPU ${degres(gpu)} · RAM ${pourcent(ram)}`;
  }
}

async function rafraichir() {
  etat = await invoke("etat");
  const nouveau = etat.personnage + etat.etat + (etat.problemes[0]?.mesure ?? "");
  if (nouveau !== sujet) {
    sujet = nouveau;
    finBulle = performance.now() + BAVARDAGE[etat.etat] * 1000;
    reinitialiserSilhouette();
  }
  personnage.changer(humeurDe(etat));
  afficherBulle();
}
setInterval(rafraichir, 1000);

// ---------------------------------------------------------------- la silhouette
// Windows demande où sont les pixels du personnage : ailleurs, les clics vont à la fenêtre du dessous. On additionne les
// images de l'animation, pour qu'un bras qui bouge reste attrapable. Marche avec n'importe quel canevas, 3D comprise.
const loupe = new OffscreenCanvas(GRILLE, GRILLE).getContext("2d", { willReadFrequently: true });
let plein = new Uint8Array(GRILLE * GRILLE), envoyee = "";

function reinitialiserSilhouette() { plein = new Uint8Array(GRILLE * GRILLE); }

function envoyerSilhouette() {
  loupe.clearRect(0, 0, GRILLE, GRILLE);
  loupe.drawImage(toile, 0, 0, GRILLE, GRILLE);
  const { data } = loupe.getImageData(0, 0, GRILLE, GRILLE);
  for (let i = 0; i < plein.length; i++) if (data[4 * i + 3] > 40) plein[i] = 1;
  const { x, y, width } = toile.getBoundingClientRect();
  const message = { x, y, cellule: width / GRILLE, lignes: Array.from({ length: GRILLE }, (_, j) => plein.subarray(j * GRILLE, (j + 1) * GRILLE).join("")) };
  const texte = JSON.stringify(message);
  if (texte !== envoyee) { envoyee = texte; invoke("silhouette", { masque: message }); }
}
setInterval(envoyerSilhouette, 250);

// ---------------------------------------------------------------- la souris
listen("survol", (e) => { survol = e.payload; afficherBulle(); });
addEventListener("contextmenu", (e) => { e.preventDefault(); invoke("menu"); });
let appui = null;
toile.addEventListener("pointerdown", (e) => { if (e.button === 0) appui = [e.screenX, e.screenY]; });
addEventListener("pointermove", (e) => {
  if (appui && Math.hypot(e.screenX - appui[0], e.screenY - appui[1]) > SEUIL_GLISSER) { appui = null; invoke("deplacer"); }
});
addEventListener("pointerup", () => { if (appui) invoke("mesures"); appui = null; });

await rafraichir();
envoyerSilhouette();
