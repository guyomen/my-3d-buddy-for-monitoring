// Les outils pour dessiner un personnage en pixel art, sur une grille de 64×64.
export const L = 64, H = 64;
// Pour chaque palier de chaleur, les mêmes que la LED ; ETEINT : capteurs introuvables
export const CHALEUR = ["#3f8cff", "#3df08a", "#ffd23f", "#ff3b3b", "#c05cff"], ETEINT = "#7d8894";

// ---------------------------------------------------------------- le dessin
export class Calque {
  constructor() { this.px = new Array(L * H).fill(null); }
  point(x, y, c) { x = Math.round(x); y = Math.round(y); if (x >= 0 && x < L && y >= 0 && y < H) this.px[y * L + x] = c; }
  bloc(x, y, l, h, c) { for (let j = 0; j < h; j++) for (let i = 0; i < l; i++) this.point(x + i, y + j, c); }
  paire(x, y, l, h, c) { this.bloc(x, y, l, h, c); this.bloc(L - x - l, y, l, h, c); }        // et son reflet
  lignes(y, bords, c) { bords.forEach(([a, b], i) => this.bloc(a, y + i, b - a + 1, 1, c)); }
  ellipse(cx, cy, rx, ry, c) {
    for (let y = Math.ceil(cy - ry); y <= cy + ry; y++) {
      const demi = rx * Math.sqrt(Math.max(0, 1 - ((y - cy) / ry) ** 2));
      for (let x = Math.ceil(cx - demi); x <= cx + demi; x++) this.point(x, y, c);
    }
  }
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
  // un objet droit posé en biais : chaque tronçon [début, fin, demi-largeur, couleur] suit l'axe qui part de (x, y)
  troncons(x, y, angle, liste) {
    const u = Math.cos(angle), v = Math.sin(angle);
    for (let j = 0; j < H; j++) for (let i = 0; i < L; i++) {
      const le_long = (i - x) * u + (j - y) * v, travers = (j - y) * u - (i - x) * v;
      for (const [a, b, demi, c, d0 = -demi] of liste) if (le_long >= a && le_long < b && travers >= d0 && travers <= demi) this.point(i, j, c);
    }
  }
  ruban(points, c) { points.forEach(([x, y, r]) => (r < 1 ? this.point(x, y, c) : this.ellipse(x, y, r, r, c))); }   // trait souple d'épaisseur variable
  teinter(c, garder) { this.px = this.px.map((p, i) => (p && garder(i % L, Math.floor(i / L), p) ? c : p)); return this; }
  cerner(c) {                 // contour d'un pixel autour de tout ce qui est dessiné
    const px = this.px, plein = new Uint8Array(L * H);
    for (let i = 0; i < L * H; i++) if (px[i]) plein[i] = 1;
    for (let i = 0; i < L * H; i++) {
      if (!plein[i]) continue;
      const x = i % L;
      if (x > 0 && !plein[i - 1]) px[i - 1] = c;
      if (x < L - 1 && !plein[i + 1]) px[i + 1] = c;
      if (i >= L && !plein[i - L]) px[i - L] = c;
      if (i < L * (H - 1) && !plein[i + L]) px[i + L] = c;
    }
    return this;
  }
  boucher(c) {                // remplit les trous enfermés dans le dessin : une silhouette pleine, facile à cliquer
    const dehors = new Uint8Array(L * H), pile = [];
    for (let i = 0; i < L; i++) pile.push(i, (H - 1) * L + i, i * L, i * L + L - 1);
    while (pile.length) {
      const i = pile.pop();
      if (dehors[i] || this.px[i]) continue;
      dehors[i] = 1;
      if (i % L > 0) pile.push(i - 1); if (i % L < L - 1) pile.push(i + 1); if (i >= L) pile.push(i - L); if (i < L * (H - 1)) pile.push(i + L);
    }
    this.px = this.px.map((p, i) => p ?? (dehors[i] ? null : c));
    return this;
  }
  poser(autre, dx = 0, dy = 0) {
    for (let y = 0; y < H; y++) for (let x = 0; x < L; x++) { const c = autre.px[y * L + x]; if (c) this.point(x + dx, y + dy, c); }
    return this;
  }
}

// ---------------------------------------------------------------- les couleurs
const rvb = (c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
export const melange = (a, b, p) => { const v = rvb(b); return "#" + rvb(a).map((u, i) => Math.round(u + (v[i] - u) * p).toString(16).padStart(2, "0")).join(""); };

// ---------------------------------------------------------------- les signes qui flottent
const SIGNES = {
  z: ["####", "..#.", ".#..", "####"], Z: ["######", "....#.", "...#..", "..#...", ".#....", "######"], "!": ["##", "##", "##", "..", "##"], "?": [".###.", "##.##", "...##", "..##.", ".....", "..##."],
  note: ["..##", "..#.", "..#.", "###.", "###."], goutte: [".#.", ".#.", "###", "###", ".#."], flamme: ["..#..", ".##..", ".###.", "#####", "#####", ".###."], etoile: ["..#..", ".###.", "#####", ".###.", "..#.."],
  eclair: ["..##", ".##.", "####", ".##.", "##.."], onde: ["..#", ".#.", "#..", "#..", "#..", ".#.", "..#"], edno: ["#..", ".#.", "..#", "..#", "..#", ".#.", "#.."],
  bulle: [".##.", "#oo#", "#oo#", ".##."],
};
export const signe = (c, nom, x, y, couleur) => c.motif(Math.round(x), Math.round(y), SIGNES[nom], { "#": couleur, o: "#e6f6ff" });
export const monte = (t, duree, decalage = 0) => ((t / duree + decalage) % 1);       // 0 → 1 en boucle
export const bat = (t, vitesse) => (Math.sin(t * vitesse) > 0 ? 1 : 0);              // 0, 1, 0, 1…

// Deux yeux en miroir, mais des reflets du même côté : la lumière vient d'un seul endroit.
export function deuxYeux(c, x, y, dessin, encre, reflets = [], dx = 0) {      // dx : le visage tourné d'un côté
  const droite = L - x - dessin[0].length + dx;
  c.motif(x + dx, y, dessin, encre);
  c.motif(droite, y, dessin.map((ligne) => [...ligne].reverse().join("")), encre);
  x += dx;
  for (const [i, j, l, h] of reflets) { c.bloc(x + i, y + j, l, h, "#ffffff"); c.bloc(droite + i, y + j, l, h, "#ffffff"); }
}
export const centrer = (c, dessin, x, y, encre) => c.motif(Math.round(x - dessin[0].length / 2), y, dessin, encre);
