// Outils du corps d'un modèle VRM : ressorts, bras par cinématique inverse, mesures. Repris de my-3d-friend-for-school, du même
// auteur.
//
// Repère de travail : le personnage regarde vers +Z (la caméra), sa gauche est vers +X, donc à droite de l'écran.
import * as THREE from "three";

const V3 = THREE.Vector3, Q4 = THREE.Quaternion;
const { clamp, lerp, degToRad: rad } = THREE.MathUtils;
const X = new V3(1, 0, 0), Y = new V3(0, 1, 0);
export const v3 = (x, y, z) => new V3(x, y, z), TAU = Math.PI * 2, hasard = (a, b) => a + Math.random() * (b - a);

/** Ressort amorti : suit une cible avec inertie. f = vivacité (Hz), a = amorti (1 = sans rebond). */
export class Ressort {
  constructor(x = 0, f = 2, a = 1) { this.x = x; this.v = 0; this.f = f; this.a = a; }
  pas(cible, dt) {
    const w = TAU * this.f, n = Math.max(1, Math.ceil(dt * 90)), h = dt / n;
    for (let i = 0; i < n; i++) {
      this.v += (w * w * (cible - this.x) - 2 * this.a * w * this.v) * h;
      this.x += this.v * h;
    }
    return this.x;
  }
}

/** Ondulation lente jamais tout à fait répétée, dans [-1, 1]. */
export const flot = (t, p) => (Math.sin(t + p) + Math.sin(t * 0.618 + p * 2.3) * 0.7 + Math.sin(t * 1.713 + p * 0.7) * 0.4) / 2.1;

const _m = new THREE.Matrix4(), _a = new V3(), _b = new V3(), _c = new V3(), _d = new V3(), _q = new Q4(), _q2 = new Q4();

/** Rotation dont les axes X et Z (à peu près) sont donnés. */
function repere(x, z, q) {
  _c.crossVectors(z, x).normalize();
  _d.crossVectors(x, _c);
  return q.setFromRotationMatrix(_m.makeBasis(x, _c, _d));
}

/** Angle de torsion d'une rotation autour de l'axe X. */
const torsionX = (q) => { const t = 2 * Math.atan2(q.x, q.w); return t > Math.PI ? t - TAU : t < -Math.PI ? t + TAU : t; };

const miroir = (q) => { q.y = -q.y; q.z = -q.z; return q; };

// ---------------------------------------------------------------------------
// Bras : cinématique inverse à deux os, calculée pour la gauche (+X), en miroir pour la droite.
// ---------------------------------------------------------------------------

/**
 * p.main   cible du poignet (repère du personnage, côté gauche)
 * p.coude  direction vers laquelle pointe le coude
 * p.doigts direction des doigts ; p.paume direction de la paume, ou p.pouce direction du pouce
 */
export function resoudreBras(m, p, droite, s) {
  const { E, L1, L2 } = m;
  const n = _a.copy(p.main).sub(E);
  const d = clamp(n.length(), Math.abs(L1 - L2) * 1.05 + 1e-4, (L1 + L2) * 0.992);
  n.normalize();
  const cosA = clamp((L1 * L1 + d * d - L2 * L2) / (2 * L1 * d), -1, 1), sinA = Math.sqrt(1 - cosA * cosA);
  const pole = _b.copy(p.coude).addScaledVector(n, -n.dot(p.coude)).normalize();
  const d1 = new V3().copy(n).multiplyScalar(cosA).addScaledVector(pole, sinA);
  const d2 = new V3().copy(n).multiplyScalar(d).addScaledVector(d1, -L1).normalize();
  const flex = Math.acos(clamp(d1.dot(d2), -1, 1));
  const versPli = new V3().copy(d2).addScaledVector(d1, -d1.dot(d2));
  if (versPli.lengthSq() < 1e-6) versPli.copy(pole).negate();
  versPli.normalize();

  const haut = repere(d1, versPli, s.haut);
  const avant = s.avant.setFromAxisAngle(Y, -flex);
  // Une partie de la torsion de l'épaule est reportée sur l'avant-bras : la peau vrille moins.
  _q2.setFromUnitVectors(X, d1).invert().multiply(haut);
  const tau = torsionX(_q2) * 0.4;
  haut.multiply(_q.setFromAxisAngle(X, -tau));
  avant.premultiply(_q.setFromAxisAngle(X, tau));

  // Main : orientation voulue dans le monde, torsion partagée entre avant-bras et poignet.
  const dx = new V3().copy(p.doigts).normalize();
  const zMain = p.pouce ? new V3().copy(p.pouce) : new V3().crossVectors(dx, new V3().copy(p.paume).negate());
  const main = repere(dx, zMain, s.main);
  _q2.copy(haut).multiply(avant).invert().multiply(main);
  const t2 = torsionX(_q2) * 0.62;
  avant.multiply(_q.setFromAxisAngle(X, t2));
  main.copy(_q2).premultiply(_q.setFromAxisAngle(X, -t2));
  if (droite) { miroir(haut); miroir(avant); miroir(main); }
  return s;
}

/** Jambe : cinématique inverse à deux os, de la hanche à la cheville ; genou : vers où il se plie. Rend l'orientation des deux os dans l'espace. */
export function resoudreJambe(m, hanche, cheville, genou) {
  const n = cheville.clone().sub(hanche), d = clamp(n.length(), m.J1 * 0.6, (m.J1 + m.J2) * 0.9995);
  n.normalize();
  const cosA = clamp((m.J1 ** 2 + d * d - m.J2 ** 2) / (2 * m.J1 * d), -1, 1), pole = genou.clone().addScaledVector(n, -n.dot(genou)).normalize();
  const d1 = n.clone().multiplyScalar(cosA).addScaledVector(pole, Math.sqrt(1 - cosA * cosA)), d2 = n.clone().multiplyScalar(d).addScaledVector(d1, -m.J1).normalize();
  // La rotule regarde du côté du pli : sans ça, la jambe vrillerait quand le corps tourne
  const oriente = (repos, vers) => {
    const avant = (axe, z) => z.clone().addScaledVector(axe, -axe.dot(z)).normalize(), base = (axe, z) => { const f = avant(axe, z); return new THREE.Matrix4().makeBasis(new V3().crossVectors(axe, f), axe, f); };
    return new Q4().setFromRotationMatrix(base(vers, pole).multiply(base(repos, new V3(0, 0, 1)).transpose()));
  };
  return { cuisse: oriente(m.versGenou, d1), tibia: oriente(m.versCheville, d2) };
}

const DOIGTS = ['Index', 'Middle', 'Ring', 'Little'];
const PHALANGES = ['Proximal', 'Intermediate', 'Distal'];
// Repli des doigts : [index, majeur, annulaire, auriculaire], écart, pouce [vers la paume, vers les doigts, repli].
export const MAINS = {
  souple: { plis: [0.2, 0.3, 0.38, 0.44], ecart: 0.04, pouce: [0.25, 0.1, 0.2] },
  ouverte: { plis: [0.05, 0.05, 0.07, 0.1], ecart: 0.13, pouce: [0, -0.25, 0] },
  plate: { plis: [0.1, 0.1, 0.12, 0.15], ecart: 0.02, pouce: [0.1, 0.1, 0.1] },
  offerte: { plis: [0.12, 0.2, 0.28, 0.32], ecart: 0.08, pouce: [0, -0.3, 0.05] },
  poing: { plis: [1.35, 1.42, 1.45, 1.45], ecart: 0, pouce: [0.75, 0.35, 0.6] },
  index: { plis: [0.18, 1.2, 1.35, 1.4], ecart: 0, pouce: [0.6, 0.3, 0.5] },
  prise: { plis: [0.95, 1.05, 1.1, 1.15], ecart: 0, pouce: [0.65, 0.3, 0.45] },       // autour d'un manche
  tenue: { plis: [0.45, 0.5, 0.55, 0.6], ecart: 0.05, pouce: [0.55, 0.1, 0.2] },        // un objet plat
  pouce: { plis: [1.4, 1.45, 1.48, 1.5], ecart: 0, pouce: [-0.15, -0.75, -0.1] },
};

export function poserDoigts(cote, forme, sortie) {
  const M = MAINS[forme], s = cote === 'left' ? 1 : -1, e = new THREE.Euler();
  DOIGTS.forEach((d, i) => PHALANGES.forEach((ph, j) => {
    const pli = M.plis[i] * [0.85, 1.1, 0.75][j], ecart = j === 0 ? M.ecart * (1.2 - i) : 0;
    sortie[`${cote}${d}${ph}`] = new Q4().setFromEuler(e.set(0, -s * ecart, -s * pli, 'YXZ'));
  }));
  const [paume, doigts, repli] = M.pouce;
  sortie[`${cote}ThumbMetacarpal`] = new Q4().setFromEuler(e.set(paume, s * doigts, 0, 'YXZ'));
  sortie[`${cote}ThumbProximal`] = new Q4().setFromEuler(e.set(repli * 0.5, s * repli * 0.7, 0, 'YXZ'));
  sortie[`${cote}ThumbDistal`] = new Q4().setFromEuler(e.set(repli * 0.3, s * repli * 0.9, 0, 'YXZ'));
  return sortie;
}

// ---------------------------------------------------------------------------
// Mesures prises sur le modèle au repos (bras en croix) : la même pose convient à un chibi et à un personnage élancé.
// ---------------------------------------------------------------------------

/** La part du cycle où un pied est posé : plus de la moitié, il y a toujours un pied au sol. */
export const APPUI = 0.6;

export function mesurer(vrm) {
  const h = vrm.humanoid;
  vrm.scene.updateMatrixWorld(true);
  const pos = (nom) => h.getNormalizedBoneNode(nom)?.getWorldPosition(new V3()) ?? null;
  const E = pos('leftUpperArm'), C = pos('leftLowerArm'), P = pos('leftHand'), tete = pos('head'), hanches = pos('hips');
  const oeil = pos('leftEye') ?? tete.clone().add(v3(0.03, 0.06, 0.03));
  const doigt = pos('leftMiddleDistal') ?? pos('leftMiddleProximal') ?? P.clone().add(v3(0.08, 0, 0));
  const cuisse = pos('leftUpperLeg'), genou = pos('leftLowerLeg'), cheville = pos('leftFoot');
  const m = {
    E, L1: E.distanceTo(C), L2: C.distanceTo(P), tete, hanches, oeil, cou: pos('neck') ?? tete.clone(),
    paume: P.distanceTo(doigt) * 1.15, cuisse, cheville, J1: cuisse.distanceTo(genou), J2: genou.distanceTo(cheville),
  };
  m.B = m.L1 + m.L2;
  // Le creux de la main, où se tient un objet : à quelle distance du poignet, et sous l'os
  m.creux = Math.min(P.distanceTo(pos('leftMiddleProximal') ?? doigt) * 1.12, 0.75 * m.paume); m.epaisseurMain = 0.1 * m.paume;
  m.bras = new Set();                                          // les maillages qui ont un bout de bras
  // De profil, les jambes d'un modèle ne sont pas tout à fait verticales au repos
  const profil = (a, b) => v3(0, b.y - a.y, b.z - a.z).normalize();
  m.versGenou = profil(cuisse, genou); m.versCheville = profil(genou, cheville);

  // Chaque os du modèle appartient à une région : bras, tête, cheveux ou corps.
  const region = new Map();
  for (const nom of Object.keys(h.humanBones)) {
    const o = h.getRawBoneNode(nom);
    if (o) region.set(o, /(Arm|Hand|Thumb|Index|Middle|Ring|Little)/.test(nom) ? 'bras' : /head|Eye|jaw/.test(nom) ? 'tete' : 'corps');
  }
  const regionDe = (os) => {
    let r = null;
    for (let o = os; o && !r; o = o.parent) { r = region.get(o) ?? null; if (r === 'tete' && o !== os) r = 'cheveux'; }
    return r ?? 'corps';
  };

  // Profils : pour chaque tranche de hauteur, la demi-largeur du corps près du plan des bras
  // et l'avancée maximale du buste.
  const N = 80, H = tete.y * 1.6, tranche = (y) => clamp(Math.floor(y / H * N), 0, N - 1);
  const largeur = new Float32Array(N), avancee = new Float32Array(N).fill(-1), relief = new Float32Array(N).fill(-1);
  const visage = [], cheveuxHaut = [];
  let sommet = 0, manche = 0;
  const osCuisse = h.getRawBoneNode('leftUpperLeg'), morceaux = new Map(), osPied = ['leftFoot', 'leftToes'].map((n) => h.getRawBoneNode(n)), semelle = [];
  const p = new V3(), si = new THREE.Vector4(), sw = new THREE.Vector4();
  vrm.scene.traverse((o) => {
    if (!o.isMesh || !o.geometry.attributes.position) return;
    const g = o.geometry.attributes, regions = o.isSkinnedMesh ? o.skeleton.bones.map(regionDe) : null;
    const pas = Math.max(1, Math.floor(g.position.count / 9000));
    for (let i = 0; i < g.position.count; i += pas) {
      o.getVertexPosition(i, p).applyMatrix4(o.matrixWorld);
      let r = 'corps', os = null;
      if (regions) {
        si.fromBufferAttribute(g.skinIndex, i); sw.fromBufferAttribute(g.skinWeight, i);
        os = sw.x >= sw.y && sw.x >= sw.z && sw.x >= sw.w ? si.x : sw.y >= sw.z && sw.y >= sw.w ? si.y : sw.z >= sw.w ? si.z : si.w;
        r = regions[os];
        if (o.skeleton.bones[os] === osCuisse) {
          if (!morceaux.has(o)) morceaux.set(o, [[], [], [], []]);
          morceaux.get(o)[Math.floor((cuisse.y - p.y) / m.J1 * 5)]?.push(cuisse.z - p.z);       // sans le genou, qui se plie
        }
        if (osPied.includes(o.skeleton.bones[os]) && p.y < cheville.y * 0.7) semelle.push(p.z - cheville.z);
      }
      if (r === 'bras') m.bras.add(o); else relief[tranche(p.y)] = Math.max(relief[tranche(p.y)], p.z);
      if (r === 'corps') {
        const t = tranche(p.y), ax = Math.abs(p.x);
        if (Math.abs(p.z - E.z) < m.B * 0.3 && ax > largeur[t]) largeur[t] = ax;
        if (ax < E.x * 1.3 && p.z > avancee[t]) avancee[t] = p.z;
      } else if (r === 'bras') {
        if (p.x > C.x && p.x < P.x) manche = Math.max(manche, E.y - p.y);
      } else {
        sommet = Math.max(sommet, p.y);
        if (r === 'tete') visage.push(p.clone()); else if (p.y > oeil.y) cheveuxHaut.push(Math.abs(p.x));
      }
    }
  });
  const lire = (t, defaut) => (y) => {        // valeur la plus prudente autour de la tranche demandée
    const i = tranche(y); let v = -1;
    for (let j = Math.max(0, i - 1); j <= Math.min(N - 1, i + 1); j++) v = Math.max(v, t[j]);
    return v > -1 ? v : defaut;
  };
  m.largeur = lire(largeur, 0);
  m.avancee = lire(avancee, E.z + 0.05);
  m.relief = lire(relief, 0);                                  // comme avancee, mais avec la tête, les cheveux et toute la largeur
  m.manche = Math.min(manche, m.B * 0.22);
  m.sommet = sommet || tete.y * 1.3;
  // Assise, l'arrière de la cuisse devient le dessous : c'est lui qui touche le siège, là où elle est la plus épaisse. Un pan de veste
  // ou de jupe est parfois attaché aux cuisses : seul compte ce qui est près du corps, sinon elle flotterait
  const rang = (d, k) => d.sort((a, q) => a - q)[Math.floor((d.length - 1) * k)] ?? 0;
  const couches = [...morceaux.values()].filter((t) => t.filter((d) => d.length).length > 1)
    .map((t) => ({ points: t.flat(), bas: Math.max(...t.map((d) => rang(d, 0.97))) })).filter((c) => c.bas > m.J1 * 0.12);
  const corps = Math.min(...couches.map((c) => c.bas)), serrees = couches.filter((c) => c.bas <= 1.4 * corps);
  m.epaisseur = clamp(rang(serrees.flatMap((c) => c.points), 0.9), m.J1 * 0.12, m.J1 * 0.6);
  m.siege = cuisse.y - clamp(Math.max(...serrees.map((c) => c.bas)), m.epaisseur, m.J1 * 0.6) - 0.02 * m.J1;

  // Le pas, en hauteurs de personnage, d'après ses jambes : de petites jambes font de petits pas, plus vifs
  semelle.sort((a, q) => a - q);
  const jambe = (m.J1 + m.J2) / m.sommet, bout = (k, defaut) => (semelle[Math.floor((semelle.length - 1) * k)] ?? defaut * m.sommet) / m.sommet;
  m.pas = {
    jambe, demi: 0.4 * jambe, centre: (cuisse.z - cheville.z) / m.sommet - 0.05 * jambe, cycle: clamp(1.05 * Math.sqrt(jambe / 0.48), 0.7, 1.15),       // demi : la moitié d'un appui ; centre : son milieu, un peu derrière le bassin ; cycle : deux pas, en secondes
    pointe: clamp(bout(0.96, 0.08), 0.02, 0.13), talon: clamp(-bout(0.04, -0.03), 0.01, 0.06), cheville: cheville.y / m.sommet,
  };
  m.pas.allure = 2 * m.pas.demi / (APPUI * m.pas.cycle);       // par seconde : à cette vitesse, le pied posé ne glisse pas

  m.prise = Math.min(E.y + 0.9 * m.B, m.sommet * 1.04 - m.paume);      // les poignets, quand elle se suspend : dans l'image

  // Visage : avancée, demi-largeur à hauteur des yeux, menton.
  m.faceZ = visage.reduce((a, q) => Math.max(a, Math.abs(q.x) < E.x && q.y < oeil.y ? q.z : -1), tete.z + 0.03);
  m.menton = visage.reduce((a, q) => (Math.abs(q.x) < E.x * 0.4 && q.z > lerp(tete.z, m.faceZ, 0.6) ? Math.min(a, q.y) : a), oeil.y);
  m.menton = clamp(m.menton, tete.y - 0.05 * m.sommet, tete.y + 0.03 * m.sommet);
  m.objet = Math.max(m.paume, 0.3 * (m.sommet - m.menton));    // l'échelle de ce qu'elle tient : d'après sa main, ou sa tête si elle a de toutes petites mains
  m.joue = visage.reduce((a, q) => (q.y > m.menton && q.y < oeil.y + (oeil.y - m.menton) ? Math.max(a, Math.abs(q.x)) : a), 0) || E.x;

  // Bras au repos : le plus petit écart qui garde manche et main hors du corps et de la jupe.
  const marge = m.manche * 0.5 + m.B * 0.02;
  let angle = 9;
  for (; angle < 33; angle++) {
    const a = rad(angle), b = rad(angle * 0.45);       // l'avant-bras retombe un peu plus droit
    const cx = E.x + m.L1 * Math.sin(a), cy = E.y - m.L1 * Math.cos(a);
    let libre = true;
    for (let k = 0.35; k <= 1.001 && libre; k += 0.13) libre = E.x + m.L1 * k * Math.sin(a) > m.largeur(E.y - m.L1 * k * Math.cos(a)) + marge * k * 0.8;
    for (let k = 0; k <= 1.001 && libre; k += 0.1) {
      const l = (m.L2 + m.paume) * k;
      libre = cx + l * Math.sin(b) > m.largeur(cy - l * Math.cos(b)) + marge;
    }
    if (libre) break;
  }
  m.repos = angle;
  return m;
}
