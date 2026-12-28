// Tout ce qu'un modèle 3D sait jouer, et ce que chaque humeur en fait. Ajouter un mouvement : une entrée dans ACTIONS, et son nom
// dans HUMEURS. Les mouvements « conduits » (marche, saut…) sont demandés par la promenade : bureau/src/promenade.rs.
import { MathUtils } from "three";
import { TAU, flot, v3 } from "./squelette.js";

const { smoothstep, degToRad: rad } = MathUtils;
const { lerp } = MathUtils, PAS_MARCHE = 0.14, TEMPS_MARCHE = 0.8;      // à cette allure, les pieds ne glissent pas : voir ALLURE, dans promenade.rs
export const DUREE_HISSE = 1.1;                               // la même que dans promenade.rs
const bosse = (t, debut, duree) => { const u = (t - debut) / duree; return u > 0 && u < 1 ? 4 * u * (1 - u) : 0; };

// Pose d'un bras, écrite pour le gauche et reflétée pour le droit. m : mesures (voir squelette.js) ; t : temps ; i : 0 à gauche, 1 à
// droite. main : où va le poignet ; coude, doigts et paume : des directions ; forme : voir MAINS.
export const POSES = {
  repos(m) {
    const a = rad(m.repos), b = rad(m.repos * 0.45);
    const main = m.E.clone().add(v3(m.L1 * Math.sin(a) + m.L2 * Math.sin(b), -m.L1 * Math.cos(a) - m.L2 * Math.cos(b) * 0.985, m.B * 0.09));
    return { main, coude: v3(0.35, 0, -1), doigts: v3(Math.sin(b) * 0.7, -1, 0.14), paume: v3(-1, -0.1, -0.25), forme: "souple" };
  },
  // --- en promenade
  marche(m, t, i) {
    const a = rad(m.repos), o = -Math.cos(t * TAU / TEMPS_MARCHE + i * Math.PI);
    return { main: v3(m.E.x + m.B * Math.sin(a) * 0.8, m.E.y - m.B * (0.93 - 0.07 * Math.abs(o)), m.E.z + (0.05 + 0.34 * o) * m.B), coude: v3(0.3, 0, -1), doigts: v3(0.05, -1, 0.35 + 0.3 * o), paume: v3(-1, 0, 0), forme: "souple" };
  },
  vol(m, t, i) {
    return { main: v3(m.E.x + 0.62 * m.B, m.E.y + (0.3 + 0.08 * Math.sin(t * 9 + i)) * m.B, m.E.z + 0.2 * m.B), coude: v3(0.3, -0.4, -1), doigts: v3(0.8, 0.6, 0.2), paume: v3(0, -1, 0.3), forme: "ouverte" };
  },
  grimpe(m, t, i) {
    const o = 0.5 + 0.5 * Math.sin(t * TAU + i * Math.PI);
    return { main: v3(Math.max(0.32 * m.B, m.joue * 0.95), lerp(m.E.y + 0.2 * m.B, m.prise, o), m.E.z + 0.32 * m.B), coude: v3(1, -0.8, -0.1), doigts: v3(0, 1, 0.25), paume: v3(0, -0.1, 1), forme: "souple" };
  },
  suspendue(m) {
    return { main: v3(Math.max(0.36 * m.B, m.joue * 0.95), m.prise, m.E.z + 0.24 * m.B), coude: v3(1, -0.5, 0), doigts: v3(0, 0.6, 1), paume: v3(0, -1, 0.6), forme: "souple" };
  },
  // Les mains restent sur le rebord pendant que le corps monte
  hisse(m, t) {
    const y = Math.max(m.prise * (1 - smoothstep(t / DUREE_HISSE, 0, 1)), m.E.y - 0.9 * m.B);
    return { main: v3(Math.max(0.4 * m.B, m.joue * 0.95), y, m.E.z + 0.3 * m.B), coude: v3(1, 0.3, -0.5), doigts: v3(0, 0.1, 1), paume: v3(0, -1, 0.2), forme: "plate" };
  },
  // --- assise : les mains sur le bord du siège, ou sur les cuisses
  bord(m) {
    const y = m.cuisse.y - m.epaisseur + 0.1 * m.B;
    return { main: v3(Math.max(m.largeur(m.cuisse.y), m.cuisse.x * 2) + 0.1 * m.B, y, m.cuisse.z + 0.12 * m.B), coude: v3(0.6, 0, -1), doigts: v3(0.25, -0.35, 1), paume: v3(0, -1, -0.3), forme: "souple" };
  },
  genoux(m) {
    return { main: v3(m.cuisse.x * 0.9, m.cuisse.y + m.epaisseur + 0.02 * m.B, m.cuisse.z + 0.5 * m.J1), coude: v3(1, -0.2, -0.5), doigts: v3(-0.35, -0.1, 1), paume: v3(0, -1, 0), forme: "souple" };
  },
  coucou(m, t) {
    const o = Math.sin(t * TAU * 1.75), x = Math.max(m.E.x + 0.5 * m.B, m.joue + 0.2 * m.B);
    return {
      main: v3(x + o * 0.09 * m.B, m.E.y + 0.36 * m.B - Math.abs(o) * 0.015 * m.B, m.E.z + 0.34 * m.B),
      coude: v3(0.75, -1, -0.1), doigts: v3(0.08 + o * 0.42, 1, 0.08), paume: v3(-0.12, 0, 1), forme: "ouverte",
    };
  },
  hanche(m) {
    const y = m.hanches.y + 0.1 * m.B;
    return { main: v3(m.largeur(y) + 0.05 * m.B, y, m.E.z + 0.06 * m.B), coude: v3(1, 0, -0.45), doigts: v3(-0.35, -0.55, 0.75), paume: v3(-1, 0.1, -0.35), forme: "plate" };
  },
  dos(m) {
    return { main: v3(0.1 * m.B, m.hanches.y + 0.16 * m.B, m.E.z - 0.36 * m.B), coude: v3(0.9, -0.2, -0.7), doigts: v3(-1, -0.35, 0), paume: v3(0, 0, -1), forme: "souple" };
  },
  devant(m, t) {
    const y = m.E.y - 0.76 * m.B;
    return { main: v3(0.09 * m.B, y + 0.01 * m.B * Math.sin(t * 2), m.avancee(y) + 0.13 * m.B), coude: v3(0.9, -0.5, -0.35), doigts: v3(-0.55, -0.8, 0.15), paume: v3(-0.25, 0.1, -1), forme: "souple" };
  },
  haut(m, t) {
    return {
      main: v3(Math.max(0.3 * m.B, m.joue * 0.95), m.E.y + (0.82 + 0.03 * Math.sin(t * 3)) * m.B, m.E.z + 0.02 * m.B),
      coude: v3(1, 0, -0.25), doigts: v3(-0.35, 1, 0), paume: v3(0.2, 0.2, 1), forme: "ouverte",
    };
  },
  visiere(m) {
    return { main: v3(m.joue * 0.95, m.oeil.y + 0.1 * m.B, m.faceZ + 0.06 * m.B), coude: v3(1, -0.35, 0), doigts: v3(-1, 0.25, 0.1), paume: v3(0, -1, -0.25), forme: "plate" };
  },
  cheveux(m, t) {
    const u = 0.5 - 0.5 * Math.cos(t * 2.4);                  // la main descend le long d'une mèche
    return { main: v3(m.joue + 0.12 * m.B, m.oeil.y - (0.1 + 0.4 * u) * m.B, m.tete.z + 0.2 * m.B), coude: v3(1, -0.8, 0), doigts: v3(-0.35, 1, -0.05), paume: v3(-1, 0, 0), forme: "souple" };
  },
  balance(m, t, i) {
    return {
      main: v3(m.E.x + (0.52 + 0.05 * Math.sin(t * 5 + i * 2)) * m.B, m.E.y - (0.56 + 0.06 * Math.sin(t * 5 + i * Math.PI)) * m.B, m.E.z + 0.18 * m.B),
      coude: v3(0.4, -0.5, -1), doigts: v3(0.85, -0.35, 0.3), paume: v3(-0.2, -1, 0.1), forme: "ouverte",
    };
  },
  // Les deux poings montent et descendent à tour de rôle
  danse(m, t, i) {
    const o = Math.sin(t * TAU + i * Math.PI), y = m.E.y - 0.2 * m.B;
    return {
      main: v3(m.E.x + 0.3 * m.B, y + o * 0.17 * m.B, Math.max(m.avancee(y) + 0.22 * m.B, m.E.z + 0.3 * m.B)),
      coude: v3(0.85, -1, -0.25), doigts: v3(-0.12, 1, 0.1), paume: v3(-0.75, 0, -0.65), forme: "poing",
    };
  },
  // Un bras en l'air, l'autre en bas, puis l'inverse
  disco(m, t, i) {
    const h = smoothstep(Math.sin(t * Math.PI + i * Math.PI), -0.55, 0.55);
    return {
      main: v3(Math.max(m.E.x + 0.42 * m.B, m.joue + 0.12 * m.B), m.E.y + (-0.45 + 1.05 * h) * m.B, m.E.z + (0.35 - 0.12 * h) * m.B),
      coude: v3(1, -0.6, -0.2), doigts: v3(0.35, -0.3 + 1.3 * h, 0.35), paume: v3(-0.3, 0, 1), forme: "index",
    };
  },
  applaudir(m, t) {
    const ouvert = 0.5 - 0.5 * Math.cos(t * TAU * 2), y = m.E.y - 0.36 * m.B;
    return {
      main: v3((0.045 + ouvert ** 0.8 * 0.22) * m.B, y - ouvert * 0.02 * m.B, m.avancee(y) + 0.27 * m.B),
      coude: v3(0.9, -0.85, -0.2), doigts: v3(-0.12 + ouvert * 0.3, 0.8, 0.62), paume: v3(-1, 0, 0.05 + ouvert * 0.2), forme: "plate",
    };
  },
  joue(m, t, i) {
    return {
      main: v3(m.joue + 0.05 * m.B, m.menton - 0.35 * m.paume + 0.01 * m.B * Math.sin(t * 2 + i), m.tete.z + 0.3 * (m.faceZ - m.tete.z) + 0.1 * m.B),
      coude: v3(0.8, -1, 0.15), doigts: v3(-0.2, 1, -0.1), paume: v3(-1, 0, 0.1), forme: "plate",
    };
  },
  bouche(m) {
    return { main: v3(0.2 * m.B, m.menton - 0.35 * m.paume, m.faceZ + 0.1 * m.B), coude: v3(0.7, -1, 0.1), doigts: v3(-0.75, 0.75, -0.05), paume: v3(-0.2, 0, -1), forme: "plate" };
  },
  menton(m) {
    return { main: v3(0.17 * m.B, m.menton - 0.62 * m.paume, m.faceZ + 0.1 * m.B), coude: v3(0.55, -1, 0.1), doigts: v3(-0.42, 1, -0.12), paume: v3(-0.35, -0.1, -1), forme: "index" };
  },
  offert(m, t) {
    const y = m.E.y - 0.4 * m.B;
    return { main: v3(m.E.x + 0.5 * m.B, y + 0.02 * m.B * Math.sin(t * 2.5), m.E.z + 0.38 * m.B), coude: v3(0.2, -1, -0.4), doigts: v3(0.85, 0.2, 0.45), paume: v3(-0.1, 1, 0.3), forme: "offerte" };
  },
  agite(m, t, i) {
    const o = Math.sin(t * TAU * 2.1 + i * 0.6);
    return {
      main: v3(Math.max(m.E.x + 0.5 * m.B, m.joue + 0.1 * m.B) + o * 0.07 * m.B, m.E.y + 0.6 * m.B, m.E.z + 0.22 * m.B),
      coude: v3(1, -0.35, -0.1), doigts: v3(0.22 + o * 0.3, 1, 0.05), paume: v3(-0.35, 0, 1), forme: "ouverte",
    };
  },
  court(m, t, i) {
    const o = Math.sin(t * TAU * 1.9 + i * Math.PI);
    return { main: v3(m.E.x + 0.2 * m.B, m.E.y + (-0.42 + 0.22 * o) * m.B, m.E.z + (0.3 + 0.16 * o) * m.B), coude: v3(0.6, -0.6, -1), doigts: v3(-0.1, 0.7, 0.7), paume: v3(-1, 0, 0), forme: "poing" };
  },
};

// Un mouvement. duree : [min, max] en secondes ; f : vivacité ; d / g : poses du bras droit (à gauche de l'écran) et du gauche ; plier : le
// coude se plie d'abord, pour lever la main devant soi ; recul : la caméra s'éloigne, pour garder les bras dans l'image ; regard : où
// portent les yeux (sinon : vous, ou la souris) ; libre : ils suivent la tête ; yeux : 1 = fermés ; corps(t, s) règle la position du corps :
//   tete, buste : x penche en avant, y tourne vers la droite de l'écran, z incline ; lacet : tout le corps tourne ; tour : pirouette ;
//   appui : d'une jambe sur l'autre ; saut, pli (genoux) ; epaules, pieds : [gauche, droit].
// Une fois sur deux, le mouvement est joué en miroir.
export const ACTIONS = {
  // --- poses du quotidien
  debout: { duree: [5, 9], f: 1.1, visage: "content", corps(t, s) { s.lacet = -0.32; s.appui = 1.1; s.buste.y = 0.1; s.tete.z = 0.05 * Math.sin(t * 0.9); s.buste.z = 0.02 * Math.sin(t * 1.1); } },
  hanche: { duree: [5, 9], f: 1.3, d: "hanche", visage: "content", corps(t, s) { s.lacet = 0.3; s.appui = -1.5; s.buste.z = 0.03; s.tete.z = -0.09 + 0.03 * Math.sin(t * 1.2); s.pieds[0].x = 0.02; s.pieds[0].lacet = 0.25; } },
  dos: { duree: [5, 9], f: 1.2, d: "dos", g: "dos", visage: "content", corps(t, s) { const o = Math.sin(t * 1.7); s.appui = 1.5 * o; s.tete.z = 0.08 * Math.sin(t * 1.7 + 0.6); s.lacet = 0.22 * Math.sin(t * 0.85); s.buste.x = -0.05; } },
  devant: { duree: [5, 8], f: 1.2, d: "devant", g: "devant", visage: "neutre", corps(t, s) { s.lacet = 0.18 * Math.sin(t * 0.7); s.appui = 0.8 * Math.sin(t * 1.1); s.tete.z = 0.1; s.tete.x = 0.04; s.epaules[0] = s.epaules[1] = 0.05; } },
  fredonne: {
    duree: [5, 8], f: 1.4, d: "balance", g: "balance", visage: "joie",
    corps(t, s) { const o = Math.sin(t * 2.7); s.appui = 1.7 * o; s.tete.z = 0.12 * Math.sin(t * 2.7 + 0.5); s.lacet = 0.2 * Math.sin(t * 1.35); s.pli = 0.012 * (1 - Math.cos(t * 5.4)) / 2; },
  },
  // --- assise ; les jambes se balancent toutes seules (voir corps.js)
  bord: { duree: [6, 10], f: 1.2, d: "bord", g: "bord", visage: "content", corps(t, s) { s.buste.x = -0.05; s.buste.z = 0.03 * Math.sin(t * 0.9); s.tete.z = 0.1 * Math.sin(t * 0.9 + 0.4); s.epaules[0] = s.epaules[1] = 0.06; } },
  genoux: { duree: [6, 10], f: 1.2, d: "genoux", g: "genoux", visage: "content", corps(t, s) { s.buste.x = 0.05; s.tete.z = 0.07 * Math.sin(t * 0.8); s.lacet = 0.15 * Math.sin(t * 0.5); } },
  // --- petites fantaisies
  coucou: { duree: [2.5, 2.5], f: 2, d: "coucou", plier: true, visage: "content", corps(t, s) { s.tete.z = 0.1 + 0.04 * Math.sin(t * 5.5); s.buste.z = 0.04; s.epaules[1] = 0.12; s.appui = -1; } },
  etire: {
    duree: [3, 3.6], f: 1.2, d: "haut", g: "haut", plier: true, recul: 1.4, visage: "joie",
    corps(t, s) { s.buste.x = -0.13; s.tete.x = -0.1; s.buste.z = 0.1 * Math.sin(t * 1.7); s.tete.z = 0.06 * Math.sin(t * 1.7); s.epaules[0] = s.epaules[1] = 0.2; },
  },
  regarde: { duree: [4, 5.5], f: 1.6, libre: true, d: "visiere", visage: "neutre", corps(t, s) { const o = Math.sin(t * 1.4); s.tete.y = 0.4 * o; s.buste.y = 0.2 * o; s.lacet = 0.35 * Math.sin(t * 1.4 - 0.4); s.buste.x = 0.08; s.appui = 0.9 * o; } },
  tour: { duree: [1.5, 1.5], f: 2.4, d: "balance", g: "balance", visage: "joie", corps(t, s) { s.tour = TAU * smoothstep(t, 0.15, 1.35); s.pli = 0.02 * bosse(t, 0, 0.3); } },
  cheveux: { duree: [3, 4.5], f: 1.5, d: "cheveux", visage: "content", corps(t, s) { s.tete.z = -0.13; s.tete.x = 0.05; s.tete.y = -0.12; s.lacet = 0.25; s.appui = -0.9; } },
  penche: { duree: [3, 4.5], f: 1.4, d: "dos", g: "dos", visage: "content", corps(t, s) { s.buste.x = 0.26; s.tete.x = -0.04; s.tete.z = 0.14 * Math.sin(t * 1.5); s.buste.z = 0.05 * Math.sin(t * 1.5); s.pli = 0.01; } },
  saute: {
    duree: [1.4, 1.4], f: 2.4, d: "balance", g: "balance", recul: 0.4, visage: "joie",
    corps(t, s) { s.saut = 0.045 * bosse(t, 0.25, 0.36) + 0.045 * bosse(t, 0.85, 0.36); s.pli = 0.03 * (bosse(t, 0, 0.3) + bosse(t, 0.6, 0.28) + bosse(t, 1.2, 0.3)); s.tete.z = 0.08 * Math.sin(t * 5); },
  },
  // --- au travail : en rythme avec la charge du PC
  danse: {
    duree: [6, 10], f: 1.8, d: "danse", g: "danse", visage: "content",
    corps(t, s) { const o = Math.sin(t * Math.PI); s.appui = 2 * o; s.tete.z = 0.1 * Math.sin(t * Math.PI + 0.5); s.tete.x = 0.04 * Math.sin(t * TAU * 2); s.pli = 0.02 * (1 - Math.cos(t * TAU * 2)) / 2; s.buste.y = 0.14 * Math.sin(t * TAU); s.lacet = 0.2 * o; pas(s, t * Math.PI, 0.025); },
  },
  disco: {
    duree: [5, 8], f: 1.8, d: "disco", g: "disco", plier: true, recul: 0.8, visage: "joie",
    corps(t, s) { const o = Math.sin(t * Math.PI); s.appui = 2.2 * o; s.buste.z = -0.08 * o; s.tete.z = 0.08 * o; s.lacet = 0.3 * o; s.pli = 0.02 * Math.abs(Math.cos(t * Math.PI)); s.epaules[0] = Math.max(0, o) * 0.15; s.epaules[1] = Math.max(0, -o) * 0.15; },
  },
  applaudit: { duree: [2.5, 4], f: 2, d: "applaudir", g: "applaudir", visage: "joie", corps(t, s) { s.appui = 1.4 * Math.sin(t * Math.PI); s.tete.z = 0.08 * Math.sin(t * Math.PI); s.pli = 0.012 * Math.abs(Math.sin(t * TAU)); } },
  // --- quelque chose ne va pas
  joues: { duree: [5, 8], f: 1.7, d: "joue", g: "joue", visage: "triste", corps(t, s) { s.tete.y = 0.25 * flot(t * 1.6, 0.5); s.tete.x = 0.07; s.buste.x = 0.05; s.buste.z = 0.05 * Math.sin(t * 2.2); s.appui = 0.9 * Math.sin(t * 2.2); s.epaules[0] = s.epaules[1] = 0.12; } },
  cherche: { duree: [4, 6], f: 1.7, libre: true, d: "visiere", visage: "reflexion", corps(t, s) { const o = Math.sin(t * 1.6); s.tete.y = 0.42 * o; s.buste.y = 0.22 * o; s.lacet = 0.45 * Math.sin(t * 1.6 - 0.4); s.buste.x = 0.12; s.appui = o; } },
  hesite: { duree: [5, 7], f: 1.6, d: "menton", visage: "triste", regard: [0.5, 0.3], corps(t, s) { s.tete.z = -0.1; s.tete.y = 0.15 * flot(t * 0.9, 1); s.lacet = -0.25; s.appui = 1.2 * Math.sin(t * 0.9); s.epaules[1] = 0.05; } },
  agite: {
    duree: [4, 6], f: 2.3, d: "agite", g: "agite", plier: true, recul: 1, visage: "surprise",
    corps(t, s) { const u = t % 1.15; s.saut = 0.06 * bosse(u, 0.3, 0.42); s.pli = 0.04 * bosse(u, 0, 0.32) + 0.03 * bosse(u, 0.7, 0.32); s.tete.y = 0.14 * Math.sin(t * TAU * 1.3); s.tete.x = -0.06; s.lacet = 0.2 * Math.sin(t * 1.4); s.epaules[0] = s.epaules[1] = 0.2; },
  },
  court: {                                                    // elle court sur place, dans un sens puis dans l'autre
    duree: [3.5, 5], f: 2.2, d: "court", g: "court", visage: "surprise",
    corps(t, s) { s.lacet = 0.75 * Math.tanh(3 * Math.sin(t * 1.9)); s.buste.x = 0.12; s.tete.x = -0.08; s.saut = 0.012 * Math.abs(Math.sin(t * TAU * 1.9)); s.buste.y = 0.12 * Math.sin(t * TAU * 1.9); pas(s, t * TAU * 1.9, 0.085); },
  },
  pense: { duree: [5, 8], f: 1.6, d: "menton", visage: "reflexion", regard: [0.5, 0.6], corps(t, s) { s.tete.z = -0.1 + 0.02 * Math.sin(t * 1.9); s.tete.y = 0.15 * flot(t * 0.9, 1); s.lacet = 0.25; s.buste.z = -0.03; s.appui = -1.2; } },
  hausse: { duree: [2.4, 3], f: 1.9, d: "offert", g: "offert", visage: "reflexion", corps(t, s) { const h = smoothstep(t, 0.1, 0.5) * (1 - smoothstep(t, 1.4, 2)); s.epaules[0] = s.epaules[1] = 0.3 * h; s.tete.z = 0.16; s.tete.y = 0.1 * Math.sin(t * 3); } },
  // --- la sieste : la tête tombe, puis se redresse
  dort: {
    duree: [25, 50], f: 0.7, visage: "neutre", yeux: 1,
    corps(t, s) { const u = (t % 8) / 8, chute = u < 0.86 ? smoothstep(u, 0.1, 0.86) : 1 - smoothstep(u, 0.86, 0.93); s.tete.x = 0.16 + 0.26 * chute; s.tete.z = 0.1; s.buste.x = 0.03 + 0.06 * chute; s.buste.z = 0.03 * Math.sin(t * 0.8); s.appui = 0.9 * Math.sin(t * 0.55); s.lacet = 0.2; s.epaules[0] = s.epaules[1] = -0.05; },
  },
  baille: { duree: [2.6, 3], f: 1.2, d: "bouche", visage: "surprise", yeux: 1, corps(t, s) { s.tete.x = -0.12; s.buste.x = -0.05; s.tete.z = 0.05; s.lacet = 0.2; s.epaules[0] = s.epaules[1] = 0.1; } },
  // --- en promenade : joués tant que la promenade le demande. cap : vers où elle se tourne, en radians, du côté où elle va
  marche: {
    f: 3, cap: 1.25, conduit: true, libre: true, d: "marche", g: "marche", visage: "content",
    corps(t, s) {
      const phase = t / TEMPS_MARCHE;
      s.pieds.forEach((p, i) => {                             // au sol, le pied recule à vitesse constante ; en l'air, il revient
        const u = (phase + i / 2) % 1, w = 2 * u - 1;
        p.z = PAS_MARCHE * (w < 0 ? 1 - 4 * u : 2 * smoothstep(w, 0, 1) - 1);
        p.haut = w < 0 ? 0 : 0.045 * Math.sin(w * Math.PI);
      });
      s.pli = 0.006 * (1 + Math.cos(phase * TAU * 2)); s.buste.x = 0.05; s.buste.y = 0.09 * Math.cos(phase * TAU); s.tete.z = 0.02 * Math.sin(phase * TAU);
    },
  },
  saut: { f: 5, cap: 0.95, conduit: true, libre: true, d: "vol", g: "vol", visage: "joie", corps(t, s) { Object.assign(s.pieds[0], { haut: 0.12, z: 0.1 }); Object.assign(s.pieds[1], { haut: 0.08, z: -0.1 }); s.buste.x = 0.14; s.tete.x = -0.1; } },
  chute: { f: 5, cap: 0.4, conduit: true, d: "agite", g: "agite", visage: "surprise", corps(t, s) { s.pieds.forEach((p, i) => { p.haut = 0.05; p.z = 0.05 * Math.sin(t * 11 + i * Math.PI); }); s.buste.z = 0.06 * Math.sin(t * 6); s.tete.x = 0.15; } },
  grimpe: {
    f: 5, cap: Math.PI, conduit: true, libre: true, d: "grimpe", g: "grimpe", visage: "neutre",
    corps(t, s) { s.pieds.forEach((p, i) => { p.haut = 0.05 + 0.06 * (1 - Math.sin(t * TAU + i * Math.PI)); p.x = 0.02; p.z = 0.05; }); s.buste.z = 0.07 * Math.sin(t * TAU); s.tete.x = -0.22; },
  },
  suspendue: { f: 5, cap: Math.PI, conduit: true, libre: true, d: "suspendue", g: "suspendue", visage: "neutre", corps(t, s) { s.pieds.forEach((p, i) => { p.haut = 0.015; p.z = 0.03 * Math.sin(t * 3 + i); }); s.buste.z = 0.04 * Math.sin(t * 3); s.tete.x = -0.3; } },
  hisse: { f: 6, cap: Math.PI, conduit: true, libre: true, d: "hisse", g: "hisse", visage: "neutre", corps(t, s) { const u = t / DUREE_HISSE; s.buste.x = 0.3 * bosse(u, 0.15, 0.8); s.tete.x = 0.1; Object.assign(s.pieds[0], { haut: 0.17 * bosse(u, 0.35, 0.65), x: 0.04 * bosse(u, 0.35, 0.65) }); s.pieds[1].haut = 0.05 * bosse(u, 0, 0.8); } },
  recoit: { duree: [0.45, 0.45], f: 6, d: "balance", g: "balance", visage: "content", corps(t, s) { s.pli = 0.07 * bosse(t, 0, 0.42); s.buste.x = 0.16 * bosse(t, 0, 0.45); } },
  // --- pendant qu'on la déplace
  portee: {
    f: 2.6, d: "balance", g: "balance", visage: "surprise",
    corps(t, s) { s.saut = 0.03; s.tete.x = 0.05; s.buste.z = 0.07 * Math.sin(t * 5); s.tete.z = -0.06 * Math.sin(t * 5); s.pieds[0].z = 0.05 * Math.sin(t * 6); s.pieds[1].z = -0.05 * Math.sin(t * 6); s.epaules[0] = s.epaules[1] = 0.15; },
  },
};

/** Lève un pied puis l'autre. phase en radians. */
export function pas(s, phase, hauteur) {
  s.pieds[0].haut += hauteur * Math.max(0, Math.sin(phase));
  s.pieds[1].haut += hauteur * Math.max(0, -Math.sin(phase));
}

// fond : poses de base, au hasard ; extra : glissés entre deux ; entree : au changement d'humeur, selon la précédente. assise : ce qui
// change quand elle est assise. jambes : de combien elles se balancent alors.
export const HUMEURS = {
  repos: { fond: ["dort"], extra: ["baille"], jambes: 0.1 },
  tranquille: { fond: ["debout", "hanche", "dos", "devant", "fredonne"], extra: ["coucou", "etire", "regarde", "tour", "cheveux", "penche", "saute"], entree: { repos: "etire" },
    assise: { fond: ["genoux", "bord", "fredonne"], extra: ["coucou", "etire", "regarde", "cheveux"] } },
  occupe: { fond: ["danse", "disco"], extra: ["applaudit", "tour", "saute"], entree: { repos: "etire" }, rythme: (energie) => 0.7 + 0.7 * energie, assise: { extra: ["applaudit"] } },
  attention: { fond: ["joues", "hesite"], extra: ["cherche"], jambes: 0.4 },
  alerte: { fond: ["agite", "court"], assise: { fond: ["agite"] }, jambes: 1.6 },
  deconnecte: { fond: ["pense", "cherche"], extra: ["hausse"] },
};
