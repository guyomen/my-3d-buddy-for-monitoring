// Courbe des dernières minutes : plusieurs séries, une seule échelle, viseur et infobulle (souris ou flèches du clavier).
import { el, svg } from "./dom.js";
import { heure } from "./format.js";

const HAUTEUR = 190, MARGE = { haut: 8, bas: 24, gauche: 40, droite: 10 };

// Morceaux continus : un capteur absent ou une veille du PC coupe la ligne au lieu d'inventer une pente
export function morceaux(points, cle, ecartMax) {
  const suites = [];
  let precedent = null;
  for (const p of points) {
    if (p[cle] == null) { precedent = null; continue; }
    if (!precedent || p.t - precedent.t > ecartMax) suites.push([]);
    suites.at(-1).push(p);
    precedent = p;
  }
  return suites;
}

export function creerCourbe(figure, { series, format, min, max, pas, nom }) {
  const legende = el("ul", { classe: "legende" });
  const dessin = svg("svg", { role: "img", tabindex: 0, "aria-label": nom });
  const infobulle = el("div", { classe: "infobulle", hidden: "" });
  figure.append(legende, dessin, infobulle);
  let donnees = { points: [], duree: 600, intervalle: 2 }, vise = null, geometrie = null;

  const presentes = () => series.filter((s) => donnees.points.some((p) => p[s.cle] != null));

  function tracer() {
    const largeur = figure.clientWidth - 32, { points, duree, intervalle } = donnees;
    if (largeur <= 0) return;
    const fin = points.at(-1)?.t ?? Date.now() / 1000, debut = fin - duree;
    const visibles = points.filter((p) => p.t >= debut), actives = presentes();
    const valeurs = visibles.flatMap((p) => actives.map((s) => p[s.cle])).filter((v) => v != null);
    const bas = Math.min(min, Math.floor(Math.min(...valeurs, min) / pas) * pas);
    const haut = Math.max(max, Math.ceil(Math.max(...valeurs, max) / pas) * pas);
    const x = (t) => MARGE.gauche + ((t - debut) / duree) * (largeur - MARGE.gauche - MARGE.droite);
    const y = (v) => HAUTEUR - MARGE.bas - ((v - bas) / (haut - bas)) * (HAUTEUR - MARGE.haut - MARGE.bas);
    geometrie = { x, y, visibles, largeur };

    const noeuds = [];
    for (let v = bas; v <= haut; v += pas) {
      noeuds.push(svg("line", { classe: v === bas ? "base" : "grille", x1: MARGE.gauche, x2: largeur - MARGE.droite, y1: y(v), y2: y(v) }),
        svg("text", { x: MARGE.gauche - 8, y: y(v) + 4, "text-anchor": "end", texte: format(v).replace(/\u00a0.*/, "") }));
    }
    const minutes = Math.round(duree / 60);
    for (const [part, texte, ancre] of [[0, `il y a ${minutes} min`, "start"], [0.5, `il y a ${minutes / 2} min`.replace(".", ","), "middle"], [1, "maintenant", "end"]]) {
      noeuds.push(svg("text", { x: x(debut + part * duree), y: HAUTEUR - 6, "text-anchor": ancre, texte }));
    }
    for (const s of actives) {
      for (const suite of morceaux(visibles, s.cle, Math.max(3 * intervalle, 5))) {
        const d = suite.map((p, i) => `${i ? "L" : "M"}${x(p.t).toFixed(1)},${y(p[s.cle]).toFixed(1)}`).join("");
        noeuds.push(svg("path", { classe: "trait", style: `--serie: var(--${s.couleur})`, d: suite.length > 1 ? d : `${d}h0.1` }));
      }
    }
    for (const s of actives) {
      const p = visibles.at(-1);
      if (p?.[s.cle] != null) noeuds.push(svg("circle", { classe: "point", style: `--serie: var(--${s.couleur})`, cx: x(p.t), cy: y(p[s.cle]), r: 4 }));
    }
    dessin.setAttribute("viewBox", `0 0 ${largeur} ${HAUTEUR}`);
    dessin.replaceChildren(...noeuds);
    legende.replaceChildren(...actives.map((s) => el("li", {},
      el("span", { classe: "cle", style: `--serie: var(--${s.couleur})` }), el("span", { texte: s.nom }), el("strong", { texte: format(points.at(-1)?.[s.cle]) }))));
    viser();
  }

  function viser() {
    dessin.querySelectorAll(".vise").forEach((n) => n.remove());
    const p = vise == null ? null : geometrie?.visibles.reduce((a, b) => (Math.abs(b.t - vise) < Math.abs(a.t - vise) ? b : a), geometrie.visibles[0]);
    infobulle.hidden = !p;
    if (!p) return;
    const { x, y, largeur } = geometrie, lues = presentes().filter((s) => p[s.cle] != null);
    dessin.append(svg("line", { classe: "viseur vise", x1: x(p.t), x2: x(p.t), y1: MARGE.haut, y2: HAUTEUR - MARGE.bas }),
      ...lues.map((s) => svg("circle", { classe: "point vise", style: `--serie: var(--${s.couleur})`, cx: x(p.t), cy: y(p[s.cle]), r: 4 })));
    infobulle.replaceChildren(el("p", { texte: heure(p.t) }), ...lues.map((s) => el("div", {},
      el("span", { classe: "cle", style: `--serie: var(--${s.couleur})` }), el("strong", { texte: format(p[s.cle]) }), el("span", { texte: s.nom }))));
    const gauche = x(p.t) + 16, aDroite = gauche + 12 + infobulle.offsetWidth < largeur + 16;
    infobulle.style.transform = `translate(${aDroite ? gauche + 12 : gauche - 12 - infobulle.offsetWidth}px, ${dessin.getBoundingClientRect().top - figure.getBoundingClientRect().top + 8}px)`;
  }

  const instant = (e) => {
    const { x, visibles, largeur } = geometrie, cadre = dessin.getBoundingClientRect();
    const px = (e.clientX - cadre.left) * (largeur / cadre.width);
    return visibles.reduce((a, b) => (Math.abs(x(b.t) - px) < Math.abs(x(a.t) - px) ? b : a), visibles[0])?.t ?? null;
  };
  dessin.addEventListener("pointermove", (e) => { if (geometrie) { vise = instant(e); viser(); } });
  dessin.addEventListener("pointerleave", () => { vise = null; viser(); });
  dessin.addEventListener("focus", () => { if (vise == null && dessin.matches(":focus-visible")) { vise = geometrie?.visibles.at(-1)?.t ?? null; viser(); } });
  dessin.addEventListener("blur", () => { vise = null; viser(); });
  dessin.addEventListener("keydown", (e) => {
    const sens = { ArrowLeft: -1, ArrowRight: 1 }[e.key], v = geometrie?.visibles;
    if (!sens || !v?.length) return;
    e.preventDefault();
    const i = v.findIndex((p) => p.t >= (vise ?? Infinity));
    vise = v[Math.min(v.length - 1, Math.max(0, (i < 0 ? v.length - 1 : i) + sens * 5))].t;
    viser();
  });
  new ResizeObserver(tracer).observe(figure);

  return (nouvelles) => { donnees = nouvelles; tracer(); };
}
