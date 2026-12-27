// Gabie, la petite vigie du grand mât : longue-vue en laiton, écharpe framboise, et des cheveux au vent qui prennent la couleur
// de la température.
import { Calque, L, bat, centrer, deuxYeux, monte, signe } from "../dessin.js";

export const NOM = "Gabie", TETE = [13, 1, 44];      // cadre de l'icône : x, y, côté
const C = {
  trait: "#3b2140", peau: "#ffe5d2", ombre: "#f3c0a6", joue: "#ff9d9a", chaud: "#ff6f63",
  cil: "#3b2140", iris: "#ffb52e", oeil: "#b9561a", pupille: "#5c2420", blanc: "#ffffff", bouche: "#b9434f", langue: "#ff7d78",
  laine: "#fbf8ff", pli: "#cfc6e4", toile: "#4f74b8", couture: "#365490", botte: "#b97a45", semelle: "#7c4a2c", revers: "#e2b27c",
  laiton: "#f2b63c", laitonClair: "#ffe08a", laitonSombre: "#b87420", cuir: "#8a4b33", cuirClair: "#b06a48", verre: "#a8e2ff", carton: "#d99f62", cartonSombre: "#ad7440", ruban: "#f6dfb4",
  eau: "#58b7f2", flamme: "#ff9a3c", jaune: "#ffd84d", rouge: "#ff5a4f",
};

// [plein, clair, sombre] pour chaque palier de chaleur, les mêmes que la LED
const CHEVEUX = [["#4a84f2", "#a3c8ff", "#2c55b5"], ["#46bf62", "#a9efa6", "#267f48"], ["#ffc62e", "#fff0a3", "#cf861d"], ["#f2503d", "#ff9f83", "#a92a37"], ["#a956f0", "#dfb0ff", "#6a2cb0"]];
const GRIS = ["#98a3b1", "#d3dbe3", "#687384"], ECHARPE = { plein: "#c93d78", clair: "#ffd9e4", sombre: "#8f2a5c" };
let cheveux;                                         // ceux de l'image en cours

// ---------------------------------------------------------------- les morceaux
function pan(c, t, vent) {               // le pan de l'écharpe, qui flotte derrière elle
  for (let i = 0; i <= 19; i++) {
    const p = i / 19, y = 38 + p * 3 + Math.sin(t * 4 * vent - p * 4.5) * 2.6 * p * vent + (1 - vent) * p * 9, x = 40 + i * (vent < 0.4 ? 0.62 : 1);
    const demi = 2.2 + p * 0.6;
    for (let v = -demi; v <= demi; v += 0.5) c.point(x, y + v, i === 13 || i === 14 ? ECHARPE.clair : v > demi - 1.2 ? ECHARPE.sombre : ECHARPE.plein);
    if (i === 19) for (const v of [-2, 0, 2]) { c.point(x + 1, y + v, ECHARPE.plein); c.point(x + 2, y + v, ECHARPE.plein); }
  }
}

function corps({ pas = 0 }) {
  const c = new Calque();
  for (const cote of [0, 1]) {                       // jambes et bottes, l'une se lève quand elle marche
    const m = (x, l) => (cote ? L - x - l : x), h = pas && (pas > 0) === Boolean(cote) ? 2 : 0;
    c.bloc(m(26, 4), 50, 4, 5 - h, C.peau);
    c.bloc(m(26, 4), 53 - h, 4, 5, C.botte);
    c.bloc(m(25, 5), 56 - h, 5, 3, C.botte);
    c.bloc(m(25, 5), 58 - h, 5, 1, C.semelle);
    c.bloc(m(26, 4), 53 - h, 4, 1, C.revers);
  }
  c.lignes(37, [[26, 37], [25, 38], [25, 38], [25, 38], [25, 38], [25, 38], [25, 38], [25, 38], [25, 38]], C.laine);
  c.paire(25, 39, 1, 7, C.pli);
  c.lignes(46, [[25, 38], [24, 39], [24, 39], [24, 39], [24, 39]], C.toile);
  c.bloc(31, 49, 2, 2, C.trait);
  c.paire(24, 50, 7, 1, C.couture);
  c.lignes(41, Array(5).fill([28, 35]), C.toile);    // salopette
  c.bloc(30, 42, 4, 2, C.couture);
  c.paire(28, 38, 1, 3, C.toile);
  c.paire(28, 41, 1, 1, C.laitonClair);
  return c.cerner(C.trait);
}

function corpsAssis() {
  const c = new Calque();
  c.lignes(44, [[26, 37], [25, 38], [24, 39], [24, 39], [24, 39], [24, 39], [24, 39]], C.laine);
  c.lignes(50, [[23, 40], [22, 41], [22, 41], [22, 41], [22, 41], [23, 40]], C.toile);
  c.bloc(28, 46, 8, 5, C.toile);
  c.cerner(C.trait);
  for (const x of [20, 35]) {                        // les bottes face à nous
    const p = new Calque();
    p.lignes(51, [[x + 2, x + 6], [x + 1, x + 7], [x, x + 8], [x, x + 8], [x, x + 8], [x, x + 8], [x + 1, x + 7], [x + 2, x + 6]], C.botte);
    p.lignes(53, [[x + 3, x + 5], [x + 2, x + 6], [x + 2, x + 6], [x + 3, x + 5]], C.semelle);
    c.poser(p.cerner(C.trait));
  }
  return c;
}

function bras(c, droite, [coude, main]) {
  const m = (x) => (droite ? L - 1 - x : x);
  c.segment(m(25), 40, m(coude[0]), coude[1], C.laine, 3);
  c.segment(m(coude[0]), coude[1], m(main[0]), main[1], C.laine, 3);
  const loin = Math.hypot(main[0] - coude[0], main[1] - coude[1]), u = (main[0] - coude[0]) / loin, v = (main[1] - coude[1]) / loin;
  c.segment(m(main[0] - u * 2), main[1] - v * 2, m(main[0] - u * 2), main[1] - v * 2, C.pli, 3);     // poignet
  c.bloc(m(main[0]) - 1, main[1] - 1, 3, 3, C.peau);
}
const POSES = {      // [coude, main] pour chaque bras
  bas: [[22, 44], [21, 48]], tient: [[20, 43], [17, 42]], leve: [[20, 41], [16, 37]], joues: [[20, 40], [20, 34]], haut: [[18, 38], [13, 31]],
  oeil: [[18, 39], [15, 29]], genoux: [[21, 44], [24, 48]], hanche: [[19, 43], [23, 46]], baton: [[19, 43], [12, 38]],
};

function longueVue(c, x, y, angle, recul = 5) {      // trois tubes emboîtés, du plus fin au plus large ; (x, y) : la main
  const haut = Math.cos(angle) < 0 ? 1 : -1;         // le côté éclairé reste en haut
  c.troncons(x, y, angle, [
    [-recul, 3 - recul, 1.6, C.laiton], [3 - recul, 4 - recul, 2.1, C.laitonClair], [4 - recul, 9 - recul, 2.1, C.cuir], [9 - recul, 11 - recul, 2.6, C.laiton],
    [11 - recul, 15 - recul, 2.6, C.cuir], [15 - recul, 17 - recul, 3.2, C.laiton], [17 - recul, 18 - recul, 2.6, C.verre],
  ]);
  c.troncons(x, y, angle, [[4 - recul, 9 - recul, haut > 0 ? 1.6 : -0.6, C.cuirClair, haut > 0 ? 0.6 : -1.6], [11 - recul, 15 - recul, haut > 0 ? 2.1 : -1, C.cuirClair, haut > 0 ? 1 : -2.1]]);
}

const YEUX = {
  ouverts: [".KKKKK.", "KKKKKKK", "KOOOOOK", "KOOPPOK", ".OOPPO.", ".OIPPI.", ".IIIII.", "..III.."],
  inquiets: ["...KKKK", ".KKKKKK", "KKOOOOK", "KOOPPOK", ".OOPPO.", ".OIPPI.", ".IIIII.", "..III.."],
  fermes: [".......", ".......", ".......", ".......", "K.....K", "KK...KK", ".KKKKK.", "......."],
  joyeux: [".......", ".......", "..KKK..", ".KKKKK.", "KK...KK", "K.....K", ".......", "......."],
  serres: [".......", "KK.....", ".KKK...", "...KKK.", "...KKK.", ".KKK...", "KK.....", "......."],
  tournis: [".KKKKK.", "K.....K", "K.KKK.K", "K.K.K.K", "K.K.KKK", "K.K....", "K..KKK.", ".KK...."],
  points: [".......", ".......", "..KKK..", ".KKKKK.", ".KKKKK.", ".KKKKK.", "..KKK..", "......."],
};
const REFLETS = { ouverts: [[1, 2, 2, 2], [4, 6, 1, 1]], inquiets: [[1, 3, 2, 1], [4, 6, 1, 1]], points: [[2, 3, 1, 1]] };
const BOUCHES = {
  sourire: ["K...K", ".KKK."], ouverte: ["KKKKK", "KRRRK", ".KRK."], ondulee: [".K..K.", "K.KK.K"], cri: [".KKKK.", "KRRRRK", "KRRRRK", ".KKKK."],
  sieste: [".KK.", "K..K", ".KK."], plate: ["KKKK"], chat: ["K..K", ".KK."], rond: [".KK.", "KRRK", ".KK."],
};

function meche(c, x, y, longueur, demi, t, vent, phase, pente = 0) {      // une mèche qui file vers la droite
  for (let i = 0; i <= longueur; i++) {
    const p = i / longueur, e = demi * (1 - p) ** 0.8, m = y + pente * i + Math.sin(t * 5 * vent - p * 3 + phase) * 1.6 * p * vent;
    for (let v = -e; v <= e; v += 0.5) c.point(x + i, m + v, v > e * 0.35 ? cheveux.sombre : cheveux.plein);
  }
}

function tete(p, t) {
  const c = new Calque(), vent = p.vent;
  meche(c, 44, 17, 9, 4, t, vent, 0, vent < 0.4 ? 0.4 : -0.15);      // les mèches au vent
  meche(c, 44, 24, 12, 4.5, t, vent, 1, vent < 0.4 ? 0.5 : 0.05);
  meche(c, 43, 30, 9, 4, t, vent, 2, vent < 0.4 ? 0.4 : 0.2);
  c.lignes(9, [[25, 37], [22, 40], [20, 42], [19, 43], [18, 44], [17, 45], [16, 46], [16, 46]], cheveux.plein);
  c.bloc(15, 17, 33, 12, cheveux.plein);
  c.lignes(29, [[15, 47], [16, 47], [16, 46], [17, 45], [18, 44]], cheveux.sombre);
  // l'épi : une girouette au sommet
  const epi = { calme: [[30, 9], [30, 7], [31, 5], [33, 4], [35, 4], [36, 5]], droit: [[31, 9], [31, 7], [31, 5], [31, 3], [31, 2]], couche: [[31, 9], [33, 8], [36, 8], [39, 9]] }[p.epi ?? "calme"];
  epi.slice(1).forEach(([x, y], i) => c.segment(...epi[i], x, y, cheveux.plein, i < 2 ? 2 : 1));
  // visage
  c.lignes(17, [...Array(13).fill([19, 44]), [20, 43], [21, 42], [23, 40], [26, 37]], C.peau);
  c.lignes(32, [[23, 40], [26, 37]], C.ombre);
  // frange balayée vers la droite, et ses ombres
  const frange = [25, 23, 21, 20, 19, 18, 18, 19, 19, 20, 20, 21, 22, 19, 19, 20, 20, 21, 22, 20, 21, 21, 22, 23, 25, 27];
  frange.forEach((bas, i) => { c.bloc(19 + i, 14, 1, bas - 14, cheveux.plein); c.point(19 + i, bas - 1, cheveux.sombre); });
  c.bloc(16, 17, 3, 15, cheveux.plein);
  c.bloc(18, 24, 1, 8, cheveux.sombre);
  c.bloc(45, 17, 3, 13, cheveux.plein);
  c.bloc(45, 26, 1, 5, cheveux.sombre);
  c.segment(23, 10, 19, 15, cheveux.clair, 1);             // reflets
  c.lignes(11, [[26, 32], [23, 28], [22, 24]], cheveux.clair);
  c.bloc(36, 12, 4, 1, cheveux.clair);
  c.segment(33, 14, 38, 18, cheveux.sombre, 1);
  c.segment(25, 14, 23, 17, cheveux.sombre, 1);
  c.cerner(C.trait);
  const encre = { K: C.cil, I: C.iris, O: C.oeil, P: C.pupille };
  if (p.visee) c.motif(21, 21, YEUX[p.yeux], encre, true);       // un œil dans la longue-vue : on ne voit que l'autre
  else deuxYeux(c, 21, 21, YEUX[p.yeux], encre, REFLETS[p.yeux]);
  const teinte = p.rougeur > 1 ? C.chaud : C.joue;
  c.paire(19, 29, 4, p.rougeur > 1 ? 2 : 1, teinte);
  if (p.rougeur === 1) c.paire(20, 30, 2, 1, teinte);
  centrer(c, BOUCHES[p.bouche], 32, 29, { K: C.bouche, R: C.langue });
  return c;
}

function echarpe() {
  const c = new Calque();
  c.lignes(34, [[24, 39], [22, 41], [21, 42], [22, 41], [24, 39]], ECHARPE.plein);
  c.lignes(37, [[22, 41], [24, 39]], ECHARPE.sombre);
  c.lignes(35, [[24, 33]], ECHARPE.clair);
  c.bloc(36, 34, 5, 5, ECHARPE.plein);
  c.bloc(36, 38, 5, 1, ECHARPE.sombre);
  c.bloc(37, 35, 2, 1, ECHARPE.clair);
  return c;
}

function caisse(c, x, y, l, h) {
  c.bloc(x, y, l, h, C.carton);
  c.bloc(x, y + h - 2, l, 2, C.cartonSombre);
  c.bloc(x + Math.floor(l / 2) - 1, y, 2, h, C.ruban);
}

// ---------------------------------------------------------------- les humeurs
function humeur({ humeur: h, cause, energie = 0 }, t) {
  const clin = t % 3.7 > 3.5, chaud = cause === "chaleur";
  switch (h) {
    case "repos": return { assise: true, gauche: "genoux", droite: "genoux", auSol: true, yeux: "fermes", bouche: "sieste", rebond: bat(t, 1.4), vent: 0.2, rougeur: 1, epi: "couche",
      effets: (c) => [0, 0.5].forEach((d) => { const m = monte(t, 4, d); signe(c, m > 0.4 ? "Z" : "z", 44 + m * 13, 14 - m * 13, cheveux.clair); }) };
    case "occupe": {
      const vite = 5 + 9 * energie, balance = Math.sin(t * vite);
      return { gauche: "baton", droite: "hanche", yeux: clin ? "fermes" : "joyeux", bouche: "ouverte", rebond: bat(t, vite * 2), pas: balance > 0 ? 1 : -1, vent: 1.3, rougeur: 1, vue: -Math.PI / 2 - 0.35 + balance * 0.35,
        effets: (c) => [0, 0.5].forEach((d) => { const m = monte(t, 2, d); if (m < 0.8) signe(c, "note", (d ? 55 : 46) + Math.sin(m * 6), 7 - m * 7, d ? cheveux.clair : C.jaune); }) };
    }
    case "attention": return chaud
      ? { gauche: "bas", droite: "leve", eventail: true, yeux: clin ? "fermes" : "inquiets", bouche: "ondulee", rebond: bat(t, 3), vent: 0.5, rougeur: 2, vue: 1.9, epi: "couche",
        effets: (c) => [0, 0.5].forEach((d) => { const m = monte(t, 1.6, d); signe(c, "goutte", d ? 43 : 15, 9 + m * 9, C.eau); }) }
      : { gauche: "haut", droite: "haut", caisses: Math.sin(t * 3), yeux: "tournis", bouche: "ondulee", rebond: bat(t, 6), vent: 0.7, rougeur: 1, bas: 4 };
    case "alerte": return { gauche: "haut", droite: "haut", yeux: "serres", bouche: "cri", rebond: bat(t, 14), tremble: Math.round(Math.sin(t * 40)), vent: 1.6, rougeur: 2, epi: chaud ? "droit" : "couche", vue: -Math.PI / 2 + Math.sin(t * 12) * 0.4,
      effets: (c) => {
        if (chaud) [0, 1].forEach((i) => signe(c, "flamme", i ? 40 : 18, 2 + ((Math.floor(t * 8) + i) % 2), i ? C.jaune : C.flamme));
        else [0, 0.33, 0.66].forEach((d, i) => { const m = monte(t, 1.2, d); if (m < 0.85) caisse(c, [2, 27, 50][i], 1 + m * (i === 1 ? 3 : 40), 9, 7); });
        if (Math.sin(t * 9) > -0.3) { signe(c, "!", chaud ? 6 : 16, chaud ? 8 : 2, C.rouge); signe(c, "!", chaud ? 56 : 46, chaud ? 8 : 2, C.rouge); }
      } };
    case "deconnecte": return { gauche: "oeil", droite: "hanche", yeux: "points", bouche: "rond", rebond: bat(t, 1.5), vent: 0.5, rougeur: 0, vue: Math.PI + Math.sin(t * 1.5) * 0.25, visee: true,
      effets: (c) => signe(c, "?", 49, 5 + Math.sin(t * 2), C.jaune) };
    default: {
      const guette = t % 12 > 8.5;                   // de temps en temps, un coup d'œil à l'horizon
      return { gauche: guette ? "oeil" : "tient", droite: "bas", yeux: guette ? "joyeux" : clin ? "fermes" : "ouverts", bouche: guette ? "chat" : "sourire", rebond: bat(t, 2.5), vent: 0.9, rougeur: 1,
        vue: guette ? Math.PI + Math.sin(t * 1.8) * 0.2 : -Math.PI / 2 - 0.35, visee: guette };
    }
  }
}

export function dessiner(etat, t) {
  const p = humeur(etat, t), image = new Calque(), dx = p.tremble ?? 0;
  const [plein, clair, sombre] = etat.humeur === "deconnecte" ? GRIS : CHEVEUX[etat.chaleur ?? 0];
  cheveux = { plein, clair, sombre };
  const dy = p.rebond + (p.assise ? 7 : p.bas ?? 0);
  const derriere = new Calque();
  pan(derriere, t, p.vent);
  image.poser(derriere.cerner(C.trait), dx, dy);
  image.poser(p.assise ? corpsAssis() : corps(p), dx);
  const membres = new Calque();
  bras(membres, false, POSES[p.gauche]);
  const agite = p.eventail ? Math.round(Math.sin(t * 12)) : 0, [coude, main] = POSES[p.droite];
  bras(membres, true, [coude, [main[0] + agite, main[1]]]);
  membres.cerner(C.trait);
  if (p.auSol) { const outil = new Calque(); longueVue(outil, 17, 56, Math.PI, 2); image.poser(outil.cerner(C.trait)); }
  if (p.vue != null) {
    const outil = new Calque(), [mx, my] = POSES[p.gauche][1];
    if (p.visee) longueVue(outil, 20, 25, p.vue, 3); else longueVue(outil, mx, my, p.vue);
    outil.cerner(C.trait);
    outil.bloc(mx - 1, my - 1, 3, 3, C.peau);
    membres.poser(outil);
  }
  const visage = tete(p, t), devant = p.visee || p.gauche === "haut";
  if (!devant) image.poser(membres, dx, p.assise ? 1 : 0);
  image.poser(visage, dx, dy);
  if (devant) image.poser(membres, dx, p.rebond + (p.bas ?? 0));
  image.poser(echarpe().cerner(C.trait), dx, dy);
  const effets = new Calque();
  if (p.caisses != null) { caisse(effets, 23 + p.caisses, 7 + p.rebond, 18, 6); caisse(effets, 26 + p.caisses * 2, 1 + p.rebond, 11, 5); }
  p.effets?.(effets);
  image.poser(effets.cerner(C.trait));
  return image.px;
}
