// Mini Miku en pixel art, dessinée par le code. Le reste de la page ne connaît que changer({ humeur, nom, cause, energie }) :
// un personnage 3D (VRM) pourra la remplacer en offrant la même fonction.
const L = 64, H = 64, IMAGES_PAR_SECONDE = 10;
const C = {
  trait: "#22303f", cheveux: "#39c5bb", clair: "#86e8df", sombre: "#22958f", peau: "#ffe6d6", ombre: "#f5c3ae", joue: "#ff9fa6",
  oeil: "#137a7f", iris: "#35cfc6", blanc: "#ffffff", rose: "#ff4f8b", noir: "#2f3a48", gris: "#4a586a", haut: "#dfe7ec", pli: "#b9c6d0",
  bouche: "#c2505e", rouge: "#ff6b5e", poireau: "#4cb04f", feuille: "#2e8b3d", eau: "#58b7f2", flamme: "#ff9a3c", jaune: "#ffd84d",
};
const VOYANT = { attention: "#fbb315", alerte: "#ff3b3b", deconnecte: "#7d8894", repos: "#2f7d78" };

// ---------------------------------------------------------------- outils de dessin
class Calque {
  constructor() { this.px = new Array(L * H).fill(null); }
  point(x, y, c) { x = Math.round(x); y = Math.round(y); if (x >= 0 && x < L && y >= 0 && y < H) this.px[y * L + x] = c; }
  bloc(x, y, l, h, c) { for (let j = 0; j < h; j++) for (let i = 0; i < l; i++) this.point(x + i, y + j, c); }
  paire(x, y, l, h, c) { this.bloc(x, y, l, h, c); this.bloc(L - x - l, y, l, h, c); }        // et son reflet
  lignes(y, bords, c) { bords.forEach(([a, b], i) => this.bloc(a, y + i, b - a + 1, 1, c)); }
  motif(x, y, dessin, couleurs, miroir = false) {
    dessin.forEach((ligne, j) => [...ligne].forEach((signe, i) => {
      if (couleurs[signe]) this.point(miroir ? L - 1 - x - i : x + i, y + j, couleurs[signe]);
    }));
  }
  segment(x0, y0, x1, y1, c, epais = 1) {
    const n = Math.ceil(Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0)) * 2) || 1;
    for (let i = 0; i <= n; i++) {
      const x = x0 + ((x1 - x0) * i) / n, y = y0 + ((y1 - y0) * i) / n;
      for (let j = 0; j < epais; j++) for (let k = 0; k < epais; k++) this.point(x + j - (epais - 1) / 2, y + k - (epais - 1) / 2, c);
    }
  }
  cerner(c = C.trait) {       // contour d'un pixel autour de tout ce qui est dessiné
    const plein = this.px.map(Boolean);
    for (let y = 0; y < H; y++) for (let x = 0; x < L; x++) {
      const i = y * L + x;
      if (!plein[i] && ((x > 0 && plein[i - 1]) || (x < L - 1 && plein[i + 1]) || (y > 0 && plein[i - L]) || (y < H - 1 && plein[i + L]))) this.px[i] = c;
    }
    return this;
  }
  poser(autre, dx = 0, dy = 0) { autre.px.forEach((c, i) => { if (c) this.point((i % L) + dx, Math.floor(i / L) + dy, c); }); }
}

// ---------------------------------------------------------------- les morceaux
function couettes(t, ampleur) {
  const c = new Calque();
  for (let y = 15; y <= 58; y++) {
    const p = (y - 15) / 43, demi = Math.max(0.5, 5.4 * Math.sin(Math.PI * Math.min(1, 0.2 + p * 0.8)) ** 0.8);
    const milieu = 9 - 3 * Math.sin(Math.PI * Math.min(1, p * 1.25)) + 3 * p * p;
    for (const cote of [0, 1]) {
      const vent = Math.sin(t * 2.2 - p * 2.4 + cote * 0.5) * ampleur * p;
      const centre = milieu + (cote ? -vent : vent);      // chaque bord arrondi à part : un contour lisse
      const x = Math.max(1, Math.round(centre - demi)), l = Math.max(1, Math.round(centre + demi) - x);
      const pose = (i, couleur) => c.point(cote ? L - 1 - x - i : x + i, y, couleur);
      for (let i = 0; i < l; i++) pose(i, C.cheveux);
      if (l > 4) { pose(l - 1, C.sombre); pose(l - 2, C.sombre); pose(2, y % 14 < 10 ? C.clair : C.cheveux); }
      if (l > 7) pose(5, y % 14 > 3 ? C.sombre : C.cheveux);
    }
  }
  return c.cerner();
}

function corps() {
  const c = new Calque();
  c.paire(26, 49, 4, 3, C.peau);                       // jambes, puis bottes
  c.paire(26, 51, 4, 8, C.noir);
  c.paire(25, 57, 5, 2, C.noir);
  c.paire(26, 51, 4, 1, C.cheveux);
  c.paire(28, 53, 1, 4, C.gris);
  c.bloc(29, 35, 6, 3, C.ombre);                       // cou
  c.lignes(37, [[27, 36], [26, 37], [26, 37], [26, 37], [27, 36], [27, 36], [27, 36]], C.haut);
  c.paire(26, 39, 1, 4, C.pli);
  c.paire(28, 37, 2, 1, C.cheveux);                    // col et cravate
  c.bloc(31, 38, 2, 6, C.cheveux);
  c.bloc(32, 39, 1, 5, C.sombre);
  c.lignes(44, [[25, 38], [24, 39], [23, 40], [22, 41], [22, 41]], C.noir);
  for (const x of [26, 30, 34, 38]) c.bloc(x, 45, 1, 3, C.gris);
  c.bloc(22, 48, 20, 1, C.cheveux);
  return c.cerner();
}

// Un bras : épaule nue, manche noire évasée, liseré turquoise, main. Les coordonnées sont celles du bras gauche.
function bras(c, droite, coude, main) {
  const m = (x) => (droite ? L - 1 - x : x);
  c.segment(m(25), 38, m(24), 40, C.peau, 2);
  c.segment(m(24), 40, m(coude[0]), coude[1], C.noir, 3);
  c.segment(m(coude[0]), coude[1], m(main[0]), main[1], C.noir, 4);
  c.bloc(droite ? m(main[0]) - 1 : main[0] - 1, main[1] - 1, 3, 3, C.peau);
  c.point(m(coude[0]), coude[1], C.cheveux);
}

const POSES = {      // [coude, main] pour chaque bras
  bas: [[22, 43], [21, 47]], leve: [[20, 40], [17, 35]], joues: [[20, 39], [21, 33]], haut: [[18, 37], [14, 30]],
};

function poireau(c, x, y, angle) {
  const u = Math.sin(angle), v = -Math.cos(angle);
  c.segment(x - u * 3, y - v * 3, x + u * 4, y + v * 4, C.blanc, 2);
  c.segment(x + u * 5, y + v * 5, x + u * 9, y + v * 9, C.poireau, 2);
  for (const ecart of [-0.45, 0, 0.45]) {
    const a = angle + ecart;
    c.segment(x + u * 9, y + v * 9, x + u * 9 + Math.sin(a) * 6, y + v * 9 - Math.cos(a) * 6, C.feuille, 1);
  }
}

const YEUX = {
  ouverts: [".KKKK.", "KKKKKK", "KWWIIK", "KWIIIK", "KIIOIK", "KIOOIK", ".IIWI.", "..II.."],
  inquiets: ["...KKK", ".KKKKK", "KWWIIK", "KWIIIK", "KIIOIK", "KIOOIK", ".IIWI.", "..II.."],
  fermes: ["......", "......", "......", "......", "K....K", ".KKKK.", "......", "......"],
  joyeux: ["......", "......", ".KKKK.", "KK..KK", "K....K", "......", "......", "......"],
  serres: ["......", "KK....", "..KK..", "....KK", "....KK", "..KK..", "KK....", "......"],
  tournis: [".KKKK.", "K....K", "K.KK.K", "K.K..K", "K.KKKK", "K.....", ".KKKK.", "......"],
  points: ["......", "......", "..KK..", ".KKKK.", ".KKKK.", "..KK..", "......", "......"],
};
const BOUCHES = {
  sourire: ["K..K", ".KK."], ouverte: ["KKKK", "KRRK", ".RR."], ondulee: [".K..K.", "K.KK.K"], cri: [".KKKK.", "KRRRRK", "KRRRRK", ".KKKK."],
  sieste: [".KK.", ".KK."], plate: ["KKKK"], chat: ["K.KK.K", ".K..K."],
};

function tete({ yeux, bouche, rougeur, voyant }) {
  const c = new Calque();
  const cap = [[25, 38], [22, 41], [20, 43], [19, 44], [18, 45], [17, 46], [17, 46]];
  c.lignes(6, cap, C.cheveux);
  c.bloc(16, 13, 32, 14, C.cheveux);
  c.lignes(27, [[16, 47], [17, 46], [17, 46], [18, 45], [19, 44], [20, 43]], C.sombre);
  // visage
  c.lignes(17, [...Array(11).fill([20, 43]), [20, 43], [21, 42], [22, 41], [24, 39], [27, 36]], C.peau);
  c.lignes(31, [[24, 39], [27, 36]], C.ombre);
  // frange en mèches, puis longues mèches de côté
  const meches = [21, 20, 19, 21, 22, 20, 19, 18, 20, 22, 23, 21, 21, 23, 22, 20, 18, 19, 20, 22, 21, 19, 20, 21];
  meches.forEach((bas, i) => c.bloc(20 + i, 15, 1, bas - 15, C.cheveux));
  meches.forEach((bas, i) => c.point(20 + i, bas - 1, C.sombre));
  c.paire(17, 20, 3, 13, C.cheveux);
  c.paire(18, 33, 2, 2, C.cheveux);
  c.paire(19, 20, 1, 13, C.sombre);
  // reflet en arc
  c.lignes(10, [[23, 29], [21, 25], [20, 22]], C.clair);
  c.bloc(33, 9, 5, 1, C.clair);
  c.bloc(31, 6, 1, 5, C.sombre);
  // nœuds noirs et roses des couettes
  c.paire(12, 10, 5, 7, C.noir);
  c.paire(13, 11, 3, 5, C.rose);
  c.paire(14, 12, 1, 3, C.noir);
  // casque : l'écouteur porte le voyant d'état
  c.paire(14, 20, 4, 8, C.noir);
  c.paire(15, 21, 2, 6, C.gris);
  c.paire(15, 23, 2, 2, voyant);
  c.segment(17, 28, 22, 31, C.noir);
  c.cerner();
  c.point(22, 31, C.rose);
  // visage : par-dessus le contour
  const encre = { K: C.trait, W: C.blanc, I: C.iris, O: C.oeil, R: C.rouge };
  c.motif(22, 22, YEUX[yeux], encre);
  c.motif(22, 22, YEUX[yeux], encre, true);
  const teinte = rougeur > 1 ? C.rouge : C.joue;
  c.paire(20, 29, 3, rougeur ? 2 : 1, teinte);
  if (rougeur > 1) c.bloc(29, 27, 6, 1, C.joue);
  const forme = BOUCHES[bouche];
  c.motif(32 - forme[0].length / 2, 29, forme, { K: C.bouche, R: C.rouge });
  return c;
}

const SIGNES = {
  z: ["###", ".#.", "###"], Z: ["####", "..#.", ".#..", "####"], "!": ["##", "##", "##", "..", "##"], "?": [".##.", "#..#", "..#.", "....", "..#."],
  note: ["..##", "..#.", "..#.", "###.", "###."], goutte: [".#.", ".#.", "###", "###", ".#."],
  flamme: ["..#..", ".##..", ".###.", "#####", "#####", ".###."], etoile: ["..#..", ".###.", "#####", ".###.", "..#.."],
};
const signe = (c, nom, x, y, couleur) => c.motif(Math.round(x), Math.round(y), SIGNES[nom], { "#": couleur });
const monte = (t, duree, decalage) => ((t / duree + decalage) % 1);       // 0 → 1 en boucle

// ---------------------------------------------------------------- les humeurs
// Chacune donne : bras, visage, rebond, agitation des couettes, et ce qui flotte autour (effets).
function humeur({ humeur: h, cause, energie }, t) {
  const clin = t % 3.7 > 3.5;
  switch (h) {
    case "repos": return { gauche: "bas", droite: "bas", yeux: "fermes", bouche: "sieste", rebond: Math.sin(t * 1.4) > 0 ? 1 : 0, vent: 0.6, rougeur: 0,
      effets: (c) => [0, 0.33, 0.66].forEach((d) => { const m = monte(t, 4, d); signe(c, m > 0.5 ? "Z" : "z", 50 + m * 8, 9 - m * 10, C.clair); }) };
    case "occupe": {
      const vite = 5 + 9 * energie, balance = Math.sin(t * vite);
      return { gauche: "bas", droite: "leve", yeux: clin ? "fermes" : "joyeux", bouche: "ouverte", rebond: Math.sin(t * vite) > 0 ? 1 : 0, vent: 2.2, rougeur: 1, poireau: 0.5 + balance * 0.9,
        effets: (c) => [0, 0.5].forEach((d) => { const m = monte(t, 2, d); signe(c, "note", 2 + d * 8 + Math.sin(m * 6) * 2, 8 - m * 12, d ? C.rose : C.jaune); }) };
    }
    case "attention": {
      const chaud = cause === "chaleur";
      return { gauche: chaud ? "bas" : "joues", droite: chaud ? "leve" : "joues", eventail: chaud, yeux: clin ? "fermes" : chaud ? "inquiets" : "tournis", bouche: "ondulee",
        rebond: Math.sin(t * 3) > 0 ? 1 : 0, vent: 1, rougeur: chaud ? 2 : 1,
        effets: (c) => {
          if (chaud) [0, 0.5].forEach((d) => { const m = monte(t, 1.6, d); signe(c, "goutte", d ? 42 : 19, 12 + m * 10, C.eau); });
          else [0, 1, 2].forEach((i) => { const a = t * 3 + (i * Math.PI * 2) / 3; signe(c, "etoile", 29 + Math.cos(a) * 17, 1 + Math.sin(a) * 2, C.jaune); });
        } };
    }
    case "alerte": return { gauche: "haut", droite: "haut", yeux: "serres", bouche: "cri", rebond: Math.sin(t * 14) > 0 ? 1 : 0, tremble: Math.round(Math.sin(t * 40)), vent: 2.6, rougeur: 2,
      effets: (c) => {
        if (cause === "chaleur") [0, 1, 2].forEach((i) => signe(c, "flamme", 22 + i * 8, (Math.floor(t * 8) + i) % 2, i % 2 ? C.jaune : C.flamme));
        if (Math.sin(t * 9) > -0.3) { signe(c, "!", 5, 4, C.rouge); signe(c, "!", 57, 4, C.rouge); }
      } };
    case "deconnecte": return { gauche: "bas", droite: "joues", yeux: clin ? "fermes" : "points", bouche: "plate", rebond: Math.sin(t * 1.5) > 0 ? 1 : 0, vent: 0.6, rougeur: 0,
      effets: (c) => signe(c, "?", 48, 3 + Math.sin(t * 2), C.jaune) };
    default: return { gauche: "bas", droite: "bas", yeux: clin ? "fermes" : "ouverts", bouche: t % 11 > 8 ? "chat" : "sourire", rebond: Math.sin(t * 2.5) > 0 ? 1 : 0, vent: 1.3, rougeur: 1,
      effets: (c) => { const m = monte(t, 5, 0); if (m < 0.5) signe(c, "note", 54 + Math.sin(m * 12) * 2, 8 - m * 18, C.rose); } };
  }
}

export function dessiner(etat, t) {
  const p = humeur(etat, t), image = new Calque(), dx = p.tremble ?? 0;
  image.poser(couettes(t, p.vent), dx, p.rebond);
  image.poser(corps(), dx);
  const membres = new Calque();
  bras(membres, false, ...POSES[p.gauche]);
  const agite = p.eventail ? Math.round(Math.sin(t * 12)) : 0, [coude, main] = POSES[p.droite];
  bras(membres, true, coude, [main[0] + agite, main[1]]);
  if (p.poireau != null) poireau(membres, L - 1 - main[0], main[1], p.poireau);
  membres.cerner();
  const visage = tete({ ...p, voyant: VOYANT[etat.humeur] ?? "#3df08a" });
  const devant = p.gauche === "joues" || p.droite === "joues" || p.droite === "leve";
  if (!devant) image.poser(membres, dx);
  image.poser(visage, dx, p.rebond);
  if (devant) image.poser(membres, dx, p.rebond);
  const effets = new Calque();
  p.effets(effets);
  image.poser(effets.cerner());
  return image.px;
}

// ---------------------------------------------------------------- l'animation
export function creerPersonnage(toile) {
  toile.width = L;
  toile.height = H;
  const ctx = toile.getContext("2d"), fixe = matchMedia("(prefers-reduced-motion: reduce)");
  let etat = { humeur: "deconnecte", nom: "", cause: "place", energie: 0 };

  function peindre(t) {
    ctx.clearRect(0, 0, L, H);
    dessiner(etat, t).forEach((c, i) => { if (c) { ctx.fillStyle = c; ctx.fillRect(i % L, Math.floor(i / L), 1, 1); } });
  }
  function icone() {           // sa tête dans l'onglet du navigateur
    const petite = document.createElement("canvas");
    petite.width = petite.height = 32;
    const dessin = petite.getContext("2d");
    dessin.imageSmoothingEnabled = false;
    dessin.drawImage(toile, 12, 3, 40, 36, 0, 1, 32, 30);
    const lien = document.querySelector("link[rel=icon]");
    if (lien) lien.href = petite.toDataURL();
  }
  peindre(1);
  setInterval(() => { if (!fixe.matches && !document.hidden) peindre(performance.now() / 1000); }, 1000 / IMAGES_PAR_SECONDE);

  return {
    changer(nouvel) {
      const autre = nouvel.humeur !== etat.humeur || nouvel.cause !== etat.cause;
      etat = nouvel;
      if (!autre) return;
      peindre(fixe.matches ? 1 : performance.now() / 1000);
      toile.setAttribute("aria-label", `Mini Miku, ${nouvel.nom}`);
      icone();
    },
  };
}
