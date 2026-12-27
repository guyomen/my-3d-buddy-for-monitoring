// Fabrique icons/icon.ico à partir du dessin du personnage : node icones.mjs
import { writeFileSync } from "node:fs";
import { dessiner } from "../src/vigie/static/js/personnage.js";

const COTE = 48, X0 = 8, Y0 = 2;      // la tête et le haut des couettes
const px = dessiner({ humeur: "tranquille", cause: "place", energie: 0 }, 3);
const couleur = (x, y) => { const c = px[(y + Y0) * 64 + x + X0]; return c ? [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)) : null; };

// Moyenne des pixels couverts : nette aux multiples de 48, lisse en dessous
function image(taille) {
  const pas = COTE / taille, n = 6, bgra = Buffer.alloc(taille * taille * 4);
  for (let y = 0; y < taille; y++) for (let x = 0; x < taille; x++) {
    const somme = [0, 0, 0]; let pleins = 0;
    for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
      const c = couleur(Math.floor((x + (i + 0.5) / n) * pas), Math.floor((y + (j + 0.5) / n) * pas));
      if (c) { pleins++; c.forEach((v, k) => (somme[k] += v)); }
    }
    const o = ((taille - 1 - y) * taille + x) * 4;          // les lignes d'un .ico vont de bas en haut
    if (pleins) [2, 1, 0].forEach((k, b) => (bgra[o + b] = Math.round(somme[k] / pleins)));
    bgra[o + 3] = Math.round((255 * pleins) / (n * n));
  }
  const entete = Buffer.alloc(40);
  entete.writeUInt32LE(40, 0); entete.writeInt32LE(taille, 4); entete.writeInt32LE(taille * 2, 8);
  entete.writeUInt16LE(1, 12); entete.writeUInt16LE(32, 14);
  return Buffer.concat([entete, bgra, Buffer.alloc(Math.ceil(taille / 32) * 4 * taille)]);
}

const tailles = [16, 24, 32, 48, 96], images = tailles.map(image);
const debut = Buffer.alloc(6 + 16 * tailles.length);
debut.writeUInt16LE(1, 2); debut.writeUInt16LE(tailles.length, 4);
let position = debut.length;
images.forEach((donnees, i) => {
  const o = 6 + 16 * i;
  debut[o] = debut[o + 1] = tailles[i];
  debut.writeUInt16LE(1, o + 4); debut.writeUInt16LE(32, o + 6);
  debut.writeUInt32LE(donnees.length, o + 8); debut.writeUInt32LE(position, o + 12);
  position += donnees.length;
});
writeFileSync(new URL("icons/icon.ico", import.meta.url), Buffer.concat([debut, ...images]));
