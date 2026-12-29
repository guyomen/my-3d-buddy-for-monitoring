// Fabrique icons/icon.ico et ../pages/icone.png : node icones.mjs. Une longue-vue, pour l'application elle-même, quel que soit le personnage choisi.
import { writeFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";
import { Calque, L } from "../pages/js/dessin.js";

const TRAIT = "#2b1b33", LAITON = ["#ffd45e", "#f0ae2e", "#b06f1a"], CUIR = ["#b8694a", "#8f4632", "#5f2b25"], VERRE = ["#e9fbff", "#7fd6ff", "#3b9be6"];
// Du plus fin au plus large : [début, fin, demi-largeur, couleurs [éclairée, normale, à l'ombre]]
const TUBES = [[0, 6, 6.5, LAITON], [6, 21, 5, CUIR], [21, 26, 8.5, LAITON], [26, 42, 7.5, CUIR], [42, 49, 11.5, LAITON]];

function longueVue() {
  const c = new Calque(), x = 10, y = 53, angle = -Math.PI / 4;
  c.troncons(x, y, angle, TUBES.flatMap(([a, b, demi, [clair, plein, sombre]]) => [[a, b, demi, plein], [a, b, -demi * 0.25, clair, -demi * 0.75], [a, b, demi, sombre, demi * 0.45]]));
  // la lentille, vue de biais
  const u = Math.SQRT1_2, cx = x + 49 * u, cy = y - 49 * u;
  for (let j = 0; j < L; j++) for (let i = 0; i < L; i++) {
    const loin = (i - cx) * u - (j - cy) * u, travers = (i - cx) * u + (j - cy) * u, r = Math.hypot(loin / 5.5, travers / 11.5);
    if (r <= 1) c.point(i, j, r > 0.8 ? LAITON[2] : travers < -2 && loin < 1 ? VERRE[0] : travers > 5 ? VERRE[2] : VERRE[1]);
  }
  return c.cerner(TRAIT).px;
}
const px = longueVue(), pris = px.flatMap((c, i) => (c ? [[i % L, Math.floor(i / L)]] : []));
const [gauche, haut] = [0, 1].map((k) => Math.min(...pris.map((p) => p[k]))), [droite, bas] = [0, 1].map((k) => Math.max(...pris.map((p) => p[k])));
const COTE = Math.max(droite - gauche, bas - haut) + 1, X0 = gauche, Y0 = haut;      // au plus près du dessin
const couleur = (x, y) => { const c = px[(y + Y0) * L + x + X0]; return c ? [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)) : null; };

// Moyenne des pixels couverts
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

// La même en PNG, pour l'écran d'accueil d'un téléphone
function png(taille) {
  const bgra = image(taille).subarray(40), lignes = Buffer.alloc(taille * (4 * taille + 1));
  for (let y = 0; y < taille; y++) for (let x = 0; x < taille; x++) {
    const o = ((taille - 1 - y) * taille + x) * 4, [b, v, r, a] = bgra.subarray(o, o + 4);
    lignes.set([r, v, b, a], y * (4 * taille + 1) + 1 + 4 * x);
  }
  const bloc = (nom, donnees) => {
    const corps = Buffer.concat([Buffer.from(nom), donnees]), avant = Buffer.alloc(4), apres = Buffer.alloc(4);
    avant.writeUInt32BE(donnees.length);
    apres.writeUInt32BE(crc32(corps));
    return Buffer.concat([avant, corps, apres]);
  };
  const entete = Buffer.from([0, 0, 0, 0, 0, 0, 0, 0, 8, 6, 0, 0, 0]);       // 8 bits, en couleurs et transparent
  entete.writeUInt32BE(taille, 0); entete.writeUInt32BE(taille, 4);
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), bloc("IHDR", entete), bloc("IDAT", deflateSync(lignes)), bloc("IEND", Buffer.alloc(0))]);
}
writeFileSync(new URL("../pages/icone.png", import.meta.url), png(192));
