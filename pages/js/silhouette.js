// Windows demande où sont les pixels du personnage : ailleurs, les clics vont à la fenêtre du dessous. On additionne les
// images des dernières secondes, pour qu'un bras qui bouge reste attrapable.
const { invoke } = window.__TAURI__.core;
const LIGNES = 64, COLONNES = 112;                              // un dessin est carré, un modèle 3D est plus large
const loupe = new OffscreenCanvas(COLONNES, LIGNES).getContext("2d", { willReadFrequently: true });
const vide = () => new Uint8Array(COLONNES * LIGNES);

/** Rend de quoi l'envoyer tout de suite, et de quoi oublier les images passées. */
export function suivreSilhouette(personnage) {
  let plein = vide(), avant = vide(), envoyee = "", reperesEnvoyes = "";
  setInterval(() => { avant = plein; plein = vide(); }, 3000);

  // Par où la promenade pose un modèle 3D sur une fenêtre. Un dessin n'en a pas : tout à zéro.
  function envoyerReperes(y, hauteur) {
    const r = personnage.reperes(), px = (part) => (r ? Math.round((y + hauteur * (1 - part)) * 10) / 10 : 0);
    const allure = Math.round(hauteur * (r?.allure ?? 0) * 10) / 10;
    const reperes = { pieds: px(r?.pieds), siege: px(r?.siege), prise: px(r?.prise), tete: px(r?.tete), allure }, texte = JSON.stringify(reperes);
    if (texte !== reperesEnvoyes) { reperesEnvoyes = texte; invoke("reperes", { reperes }); }
  }

  function envoyer() {
    const toile = personnage.image(), { x, y, width, height } = toile.getBoundingClientRect();
    if (!width) return;                          // un modèle 3D se prépare
    envoyerReperes(y, height);
    const cellule = height / LIGNES;
    loupe.clearRect(0, 0, COLONNES, LIGNES);
    loupe.drawImage(toile, 0, 0, width / cellule, LIGNES);
    const { data } = loupe.getImageData(0, 0, COLONNES, LIGNES);
    for (let i = 0; i < plein.length; i++) if (data[4 * i + 3] > 40) plein[i] = 1;
    const vus = plein.map((p, i) => p | avant[i]);
    const zone = document.querySelector("#reponses:not([hidden])")?.getBoundingClientRect();        // les réponses de la bulle se cliquent aussi
    const boutons = zone ? [zone.x, zone.y, zone.width, zone.height] : null;
    const message = { x, y, cellule, boutons, lignes: Array.from({ length: LIGNES }, (_, j) => vus.subarray(j * COLONNES, (j + 1) * COLONNES).join("")) };
    const texte = JSON.stringify(message);
    if (texte !== envoyee) { envoyee = texte; invoke("silhouette", { masque: message }); }
  }
  setInterval(envoyer, 250);

  return { envoyer, oublier() { plein = vide(); avant = vide(); } };
}
