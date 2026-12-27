// Aurélie, la méduse maître-nageuse : elle flotte dans sa bouée, son sifflet au cou, et toute son ombrelle prend la couleur de la
// température.
import { Calque, L, bat, centrer, deuxYeux, melange, monte, signe } from "../dessin.js";

export const NOM = "Aurélie", TETE = [8, 3, 47];    // cadre de l'icône : x, y, côté
const C = {
  trait: "#472a55", rose: "#ff9fc6", joue: "#ff8fa8", chaud: "#ff6464", iris: "#8f7bff", oeil: "#4b3bb0", pupille: "#2b1f63", bouche: "#a83e63", langue: "#ff7d8f",
  bouee: "#ffffff", bande: "#ff6b4a", bandeClaire: "#ff9474", bandeSombre: "#cf4a38", boueeSombre: "#cfd3ea", corde: "#5f6fb5", laiton: "#ffd04a", laitonSombre: "#d1902a",
  eau: "#58b7f2", flamme: "#ff9a3c", jaune: "#ffd84d", rouge: "#ff5a4f",
};

// Pour chaque palier de chaleur, les mêmes que la LED
const OMBRELLE = ["#4c9dff", "#4bd67c", "#ffd23f", "#ff5548", "#b65cff"], GRIS = "#a3adb8";

// ---------------------------------------------------------------- les morceaux
const courbe = ([a, b, d], n = 24) => Array.from({ length: n + 1 }, (_, i) => { const p = i / n; return [(1 - p) ** 2 * a[0] + 2 * p * (1 - p) * b[0] + p * p * d[0], (1 - p) ** 2 * a[1] + 2 * p * (1 - p) * b[1] + p * p * d[1], p]; });

function filaments(ton, t, { nage = 1, etat }) {       // les tentacules, sous la bouée
  const c = new Calque();
  if (etat === "pelote") {                            // tout emmêlés
    for (const x of [27, 32, 37]) c.ruban(courbe([[x, 45], [x + Math.sin(t * 3 + x), 48], [32, 51]]).map(([u, v]) => [u, v, 1.2]), ton.plein);
    c.ellipse(31.5, 53, 7.6, 5.6, ton.plein);
    c.cerner(C.trait);
    for (const [r, k] of [[6, 1], [4, -1], [2, 1]]) for (let a = 0; a < 5.4; a += 0.08) c.point(31.5 + Math.cos(a * k + r) * r, 53 + Math.sin(a * k + r) * r * 0.72, r === 4 ? ton.pale : ton.sombre);
    const bout = new Calque();
    bout.ruban(courbe([[38, 54], [43, 58], [45, 52 + Math.sin(t * 4)]]).map(([u, v, p]) => [u, v, 1.3 - p * 0.6]), ton.plein);
    return c.poser(bout.cerner(C.trait));
  }
  [20, 27.7, 35.3, 43].forEach((x, i) => {
    const un = new Calque(), dehors = (x - 31.5) / 11.5, long = etat === "raides" ? 12 : etat === "mous" ? 10 : 14 - Math.abs(dehors) * 2;
    for (let k = 0; k <= 30; k++) {
      const p = k / 30, onde = etat === "raides" ? Math.sin(t * 30 + i) * 0.4 : Math.sin(t * 3 * nage - p * 4 + i * 0.5) * 2 * p;
      un.ruban([[x + onde + dehors * p * (etat === "raides" ? 7 : etat === "mous" ? 5 : 2), 45 + p * long, 2.3 - p * 0.8]], p > 0.7 ? ton.clair : i % 2 ? ton.sombre : ton.plein);
    }
    c.poser(un.cerner(C.trait));
  });
  return c;
}

function ombrelle(ton, p) {
  const c = new Calque(), g = p.pulse ?? 0, rx = 21.5 + g, haut = 5 + g, bas = 30, ry = bas - haut + 0.4;
  for (let y = haut; y <= 38; y++) {
    const demi = y <= bas ? rx * Math.sqrt(Math.max(0, 1 - ((bas - y) / ry) ** 2)) ** 0.92 : rx + (y - bas) * 0.45;      // un dôme, puis un bord qui s'évase
    for (let x = Math.ceil(31.5 - demi); x <= 31.5 + demi; x++) {
      const feston = 32.6 + Math.sqrt(Math.abs(Math.sin(((x - 31.5) / (rx * 2 + 4)) * Math.PI * 5 + Math.PI / 2))) * 3.4;      // l'ourlet en cinq vagues
      if (y <= feston) c.point(x, y, y > feston - 2 ? ton.clair : ton.plein);
    }
  }
  const dans = (x, y, cx, cy, a, b) => ((x - cx) / a) ** 2 + ((y - cy) / b) ** 2 <= 1;
  c.teinter(ton.sombre, (x, y, q) => q === ton.plein && !dans(x, y, 30, 31, rx - 0.6, ry - 0.2));
  c.teinter(ton.moyen, (x, y, q) => q !== ton.clair && dans(x, y, 31.5, 32, 19, 16));       // la lumière vient de l'intérieur
  c.teinter(ton.pale, (x, y, q) => q !== ton.clair && dans(x, y, 31.5, 32, 17, 12.6));
  for (const [x, y] of [[25, 11], [32, 9], [39, 11]]) c.motif(x - 2, y - 1, [".##.", "#..#", "#..#"], { "#": ton.clair });      // les anneaux de l'aurélie
  c.segment(14, 22, 17, 16, ton.pale, 2);
  c.bloc(18, 13, 2, 2, ton.pale);
  return c.cerner(C.trait);
}

const YEUX = {
  ouverts: [".KKKKK.", "KKKKKKK", "KOOOOOK", "KOPPPOK", "KOPPPOK", "KOPPPOK", "KIOPOIK", ".IIIII.", "..III.."],
  inquiets: ["....KKK", "..KKKKK", "KKKOOOK", "KOPPPOK", "KOPPPOK", "KOPPPOK", "KIOPOIK", ".IIIII.", "..III.."],
  fermes: [".......", ".......", ".......", ".......", ".......", "K.....K", "KK...KK", ".KKKKK.", "......."],
  joyeux: [".......", ".......", "..KKK..", ".KKKKK.", "KK...KK", "K.....K", ".......", ".......", "......."],
  serres: [".......", "KK.....", ".KKK...", "...KKK.", ".....KK", "...KKK.", ".KKK...", "KK.....", "......."],
  tournis: [".KKKKK.", "K.....K", "K.KKK.K", "K.K.K.K", "K.K.KKK", "K.K....", "K..KKK.", ".KK....", "......."],
  points: [".......", ".......", "..KKK..", ".KKKKK.", ".KKKKK.", ".KKKKK.", "..KKK..", ".......", "......."],
};
const REFLETS = { ouverts: [[1, 2, 2, 3], [4, 6, 2, 1]], inquiets: [[1, 3, 2, 2], [4, 6, 2, 1]], points: [[2, 3, 1, 1]] };
const BOUCHES = {
  sourire: ["K...K", ".KKK."], ouverte: ["KKKKK", "KRRRK", ".KKK."], ondulee: [".K..K.", "K.KK.K"], cri: [".KKKK.", "KRRRRK", "KRRRRK", ".KKKK."],
  sieste: [".KK.", "K..K", ".KK."], plate: ["KKKK"], chat: ["K.K.K", ".K.K."],
};
const SIFFLET = [".JJJJJJJ", "JJTTJJJJ", "JJTTJ...", "JJJJJ...", ".SSS...."];

function visage(c, p) {
  deuxYeux(c, 19, 19, YEUX[p.yeux], { K: C.trait, I: C.iris, O: C.oeil, P: C.pupille }, REFLETS[p.yeux]);
  if (p.rougeur) c.paire(15, 28, 4, p.rougeur > 1 ? 3 : 2, p.rougeur > 1 ? C.chaud : C.joue);
  if (p.bouche !== "sifflet") centrer(c, BOUCHES[p.bouche], 32, 27, { K: C.bouche, R: C.langue });
  return c;
}

function bouee() {                            // un anneau couché : ses deux bouts ronds dépassent de l'ombrelle
  const c = new Calque(), bande = (x) => { const d = Math.abs(x - 31.5); return (d > 7 && d < 13) || d > 19; };
  for (let x = 11; x <= 52; x++) {
    const d = Math.abs(x - 31.5) / 21.2, creux = 1.6 * (1 - d * d), demi = 4 * Math.sqrt(1 - Math.max(0, (d - 0.78) / 0.22) ** 2);      // l'avant descend un peu : on le voit d'en haut
    for (let y = Math.ceil(41 + creux - demi); y <= 41 + creux + demi; y++) {
      const v = (y - 41 - creux) / 4;
      c.point(x, y, bande(x) ? (v > 0.45 ? C.bandeSombre : v < -0.45 ? C.bandeClaire : C.bande) : v > 0.45 ? C.boueeSombre : C.bouee);
    }
  }
  return c.cerner(C.trait);
}

const BRAS = {       // [épaule, milieu, main] de chaque bras
  bas: [[23, 37], [16, 36], [18, 42]], haut: [[20, 38], [6, 41], [5, 29]], leve: [[20, 38], [7, 42], [6, 34]], joues: [[20, 39], [11, 40], [15, 32]],
  accoude: [[24, 37], [21, 37], [23, 41]], evente: [[20, 38], [9, 43], [5, 38]], bouche: [[20, 39], [21, 38], [28, 34]],
};
function bras(ton, droite, pose, t, agite = 0) {
  const c = new Calque(), m = (x) => (droite ? L - 1 - x : x), points = courbe(BRAS[pose]);
  c.ruban(points.map(([x, y, p]) => [m(x - agite * p), y + (p > 0.5 ? Math.round(Math.sin(t * 2.5) * 0.6) : 0), p > 0.85 ? 2.2 : 1.5]), ton.moyen);
  return c.cerner(C.trait);
}

// ---------------------------------------------------------------- les humeurs
function humeur({ humeur: h, cause, energie = 0 }, t) {
  const clin = t % 3.9 > 3.7, chaud = cause === "chaleur", flotte = Math.round(Math.sin(t * 1.8) * 1.3);
  switch (h) {
    case "repos": return { gauche: "accoude", droite: "accoude", yeux: "fermes", bouche: "sieste", flotte: 1 + Math.round(Math.sin(t * 1.1)), nage: 0.4, etat: "mous", rougeur: 1, pulse: Math.sin(t * 1.1) > 0.3 ? 1 : 0,
      effets: (c) => [0, 0.5].forEach((d) => { const m = monte(t, 4, d); signe(c, m > 0.4 ? "Z" : "z", 46 + m * 11, 13 - m * 12, C.rose); }) };
    case "occupe": {
      const vite = 4 + 8 * energie, balance = Math.sin(t * vite);
      return { gauche: balance > 0 ? "leve" : "bas", droite: balance > 0 ? "bas" : "leve", yeux: clin ? "fermes" : "joyeux", bouche: "ouverte", flotte: Math.round(balance * 1.4), nage: 1.4 + energie * 2, rougeur: 1, pulse: balance > 0.2 ? 1 : balance < -0.6 ? -1 : 0,
        effets: (c) => [0, 0.5].forEach((d) => { const m = monte(t, 2, d); if (m < 0.8) signe(c, "note", (d ? 56 : 4) + Math.sin(m * 6), 12 - m * 11, d ? C.rose : C.jaune); }) };
    }
    case "attention": return chaud
      ? { gauche: "bas", droite: "evente", agite: Math.round(Math.sin(t * 12) * 2), yeux: clin ? "fermes" : "inquiets", bouche: "ondulee", flotte: 1 + flotte, nage: 0.6, etat: "mous", rougeur: 2,
        effets: (c) => [0, 0.5].forEach((d) => { const m = monte(t, 1.6, d); signe(c, "goutte", d ? 49 : 12, 8 + m * 9, C.eau); }) }
      : { gauche: "joues", droite: "joues", yeux: "tournis", bouche: "ondulee", flotte, etat: "pelote", rougeur: 1,
        effets: (c) => [0, 1].forEach((i) => { const a = t * 2.5 + i * Math.PI; signe(c, "etoile", 29 + Math.cos(a) * 24, 3 + Math.sin(a) * 2, C.jaune); }) };
    case "alerte": return { gauche: "haut", droite: "bouche", yeux: "serres", bouche: "sifflet", flotte: bat(t, 14), tremble: Math.round(Math.sin(t * 40)), etat: chaud ? "raides" : "pelote", rougeur: 2, pulse: bat(t, 9),
      effets: (c) => {
        if (chaud) [0, 1].forEach((i) => signe(c, "flamme", i ? 53 : 6, 3 + ((Math.floor(t * 8) + i) % 2), i ? C.jaune : C.flamme));
        else [0, 1].forEach((i) => signe(c, "eclair", i ? 46 : 14, 51 + ((Math.floor(t * 8) + i) % 2), C.jaune));
        const souffle = Math.floor(t * 8) % 3;       // le coup de sifflet, de chaque côté
        if (souffle) { signe(c, "onde", 7 - souffle * 2, 15, C.jaune); signe(c, "edno", 54 + souffle * 2, 15, C.jaune); }
        if (!chaud && Math.sin(t * 9) > -0.3) { signe(c, "!", 5, 4, C.rouge); signe(c, "!", 57, 4, C.rouge); }
      } };
    case "deconnecte": return { gauche: "bas", droite: "joues", yeux: clin ? "fermes" : "points", bouche: "plate", flotte, nage: 0.6, rougeur: 0,
      effets: (c) => signe(c, "?", 53, 4 + Math.sin(t * 2), C.jaune) };
    default: return { gauche: t % 10 > 8.2 ? "leve" : "bas", droite: "bas", yeux: clin ? "fermes" : "ouverts", bouche: t % 10 > 8.2 ? "ouverte" : "sourire", flotte, rougeur: 1, pulse: Math.sin(t * 1.8 + 1) > 0.4 ? 1 : 0,
      effets: (c) => [0, 0.45].forEach((d) => { const m = monte(t, 5, d); if (m < 0.7) signe(c, "bulle", (d ? 56 : 3) + Math.sin(m * 9), 14 - m * 17, C.eau); }) };
  }
}

export function dessiner(etat, t) {
  const p = humeur(etat, t), image = new Calque(), dx = p.tremble ?? 0, dy = p.flotte, base = etat.humeur === "deconnecte" ? GRIS : OMBRELLE[etat.chaleur ?? 0];
  const ton = { plein: base, clair: melange(base, "#ffffff", 0.45), moyen: melange(base, "#fff6f2", 0.5), pale: melange(base, "#fffaf6", 0.74), sombre: melange(base, C.trait, 0.24) };
  image.poser(filaments(ton, t, p), dx, dy);
  const cou = new Calque();
  cou.bloc(21, 32, 22, 8, ton.sombre);
  image.poser(cou.cerner(C.trait), dx, dy);
  image.poser(bouee(), dx, dy);
  const bras1 = bras(ton, false, p.gauche, t), bras2 = bras(ton, true, p.droite, t, p.agite), devant = ["joues", "bouche"];
  if (!devant.includes(p.gauche)) image.poser(bras1, dx, dy);
  if (!devant.includes(p.droite)) image.poser(bras2, dx, dy);
  image.poser(visage(ombrelle(ton, p), p), dx, dy);
  if (devant.includes(p.gauche)) image.poser(bras1, dx, dy);
  if (devant.includes(p.droite)) image.poser(bras2, dx, dy);
  const sifflet = new Calque();
  if (p.bouche !== "sifflet") { sifflet.segment(25, 36, 30, 39, C.corde); sifflet.segment(38, 36, 34, 39, C.corde); }
  sifflet.motif(p.bouche === "sifflet" ? 25 : 28, p.bouche === "sifflet" ? 27 : 39, SIFFLET, { J: C.laiton, S: C.laitonSombre, T: C.trait });
  image.poser(sifflet.cerner(C.trait), dx, dy);
  image.boucher(C.trait);
  const effets = new Calque();
  p.effets?.(effets);
  image.poser(effets.cerner(C.trait));
  return image.px;
}
