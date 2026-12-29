// Ce qu'un modèle 3D tient dans la main : un micro, un téléphone, une longue-vue, un poireau. Dessinés ici, en code : aucun fichier.
//
// Repère d'un objet, dans la main gauche, bras en croix : x vers le bout des doigts, y vers le dos de la main, z vers le pouce. L'origine
// est au creux de la main, l'unité est à peu près la longueur de la main. La main droite est en miroir. C'est la pose qui dit ce que la main
// tient : voir tenir(), dans mouvements.js.
import * as THREE from "three";
import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";
import { Ressort, v3 } from "./squelette.js";

const TRAIT = "#2b1b33", LAITON = "#f0ae2e", CUIR = "#8f4632", EPAISSEUR = 0.022;      // les couleurs de la longue-vue de l'icône

function peindre(geometrie, couleur) {
  const c = new THREE.Color(couleur), n = geometrie.attributes.position.count;
  geometrie.deleteAttribute("uv");
  geometrie.setAttribute("color", new THREE.BufferAttribute(new Float32Array(n * 3).map((_, i) => [c.r, c.g, c.b][i % 3]), 3));
  return geometrie.index ? geometrie.toNonIndexed() : geometrie;
}
/** Un tube le long de z, de a à b ; ra et rb : ses rayons. */
const tube = (a, b, ra, rb, couleur) => peindre(new THREE.CylinderGeometry(rb, ra, b - a, 18).rotateX(Math.PI / 2).translate(0, 0, (a + b) / 2), couleur);
const boule = (z, r, couleur) => peindre(new THREE.SphereGeometry(r, 18, 12).translate(0, 0, z), couleur);
/** Un rectangle aux coins ronds, à plat dans x et z ; y : où est sa face du côté de la paume. */
function plaque(largeur, bas, haut, y, epaisseur, rayon, couleur) {
  const s = new THREE.Shape(), l = largeur / 2, r = rayon;
  s.moveTo(-l + r, bas).lineTo(l - r, bas).quadraticCurveTo(l, bas, l, bas + r).lineTo(l, haut - r).quadraticCurveTo(l, haut, l - r, haut);
  s.lineTo(-l + r, haut).quadraticCurveTo(-l, haut, -l, haut - r).lineTo(-l, bas + r).quadraticCurveTo(-l, bas, -l + r, bas);
  return peindre(new THREE.ExtrudeGeometry(s, { depth: epaisseur, bevelEnabled: false, curveSegments: 4 }).rotateX(Math.PI / 2).translate(0, y + epaisseur, 0), couleur);
}
/** Une feuille de poireau : une lame pliée, qui s'écarte en montant. */
function feuille(angle, longueur, ecart, couleur) {
  const g = new THREE.BoxGeometry(0.2, 0.05, longueur, 1, 1, 6), p = g.attributes.position;
  for (let i = 0; i < p.count; i++) {
    const u = Math.max(0, p.getZ(i) / longueur + 0.5), large = 1 - 0.75 * u ** 3;
    p.setXYZ(i, p.getX(i) * large, p.getY(i) * large + 0.05 + ecart * u ** 1.6, 0.55 + longueur * u * (1 - 0.12 * ecart * u));
  }
  g.computeVertexNormals();
  return peindre(g.rotateZ(angle), couleur);
}

// rayon : de quoi écarter la paume de l'origine
export const OBJETS = {
  micro: { rayon: 0.09, formes: () => [tube(-0.5, 0.4, 0.075, 0.115, "#3a3f55"), tube(0.02, 0.1, 0.112, 0.114, "#ff5fa2"), tube(0.38, 0.46, 0.15, 0.17, "#d8dcea"), boule(0.58, 0.2, "#9aa3bb")] },
  telephone: {
    rayon: 0.05,
    formes: () => [plaque(0.68, -0.45, 0.95, -0.05, 0.1, 0.12, "#ff7fae"), plaque(0.58, -0.38, 0.88, -0.062, 0.02, 0.08, "#cdf3ff"),
      plaque(0.24, 0.6, 0.86, 0.045, 0.03, 0.08, "#5b3a5e"), plaque(0.1, 0.68, 0.78, 0.07, 0.02, 0.045, "#e9fbff")],
  },
  // Du plus fin, contre l'œil, au plus large : le pouce est du côté de l'œil
  longuevue: {
    rayon: 0.14,
    formes: () => [tube(0.62, 0.78, 0.13, 0.14, LAITON), tube(0.2, 0.64, 0.11, 0.105, CUIR), tube(0.1, 0.24, 0.17, 0.17, LAITON), tube(-0.55, 0.12, 0.17, 0.15, CUIR),
      tube(-0.85, -0.53, 0.23, 0.2, LAITON), tube(-0.87, -0.84, 0.18, 0.18, "#7fd6ff")],
  },
  poireau: {
    rayon: 0.09,
    formes: () => [tube(-0.72, -0.64, 0.07, 0.12, "#e9dfc4"), tube(-0.65, 0.05, 0.12, 0.1, "#fbfbf0"), tube(0.05, 0.6, 0.1, 0.115, "#bfe08a"),
      ...[[0.2, 1.05, 0.22, "#4fae55"], [1.9, 0.9, 0.45, "#3f9a4c"], [3.4, 1.15, 0.3, "#5cbb5a"], [5, 0.85, 0.5, "#459f4e"]].map((f) => feuille(...f))],
  },
};

/** Un objet et son contour, comme sur les modèles. devant : assise ou en mode Tête, il passe devant le bord avec la main. */
function fabriquer({ formes }) {
  const forme = mergeGeometries(formes()), contour = forme.clone(), { position: p, normal: n } = contour.attributes;
  for (let i = 0; i < p.count; i++) p.setXYZ(i, p.getX(i) + n.getX(i) * EPAISSEUR, p.getY(i) + n.getY(i) * EPAISSEUR, p.getZ(i) + n.getZ(i) * EPAISSEUR);
  for (const g of [forme, contour]) g.setAttribute("devant", new THREE.BufferAttribute(new Float32Array(p.count).fill(1), 1));
  const groupe = new THREE.Group();
  groupe.add(new THREE.Mesh(forme, new THREE.MeshToonMaterial({ vertexColors: true })), new THREE.Mesh(contour, new THREE.MeshBasicMaterial({ color: TRAIT, side: THREE.BackSide })));
  for (const o of groupe.children) o.frustumCulled = false;
  groupe.visible = false;
  return groupe;
}

/** Les objets d'un modèle, un jeu par main. À créer quand il a encore les bras en croix, après l'avoir mesuré. */
export class Objets {
  constructor(vrm, m) {
    this.tenus = [];
    this.taille = m.objet;
    for (const [cote, sens] of [["left", 1], ["right", -1]]) {
      const os = vrm.humanoid.getRawBoneNode(`${cote}Hand`), poignet = vrm.humanoid.getNormalizedBoneNode(`${cote}Hand`).getWorldPosition(v3(0, 0, 0));
      for (const [nom, objet] of Object.entries(OBJETS)) {
        const groupe = fabriquer(objet), place = new THREE.Group();
        // Debout face à la caméra, comme le personnage au repos ; ensuite, il suit l'os de la main
        place.position.copy(poignet).add(v3(sens * m.creux, -m.epaisseurMain - objet.rayon * m.objet, 0));
        place.updateMatrixWorld();
        place.add(groupe);
        os.attach(place);
        for (const o of groupe.children) m.bras.add(o);          // en mode Tête, il est coupé comme les bras
        this.tenus.push({ cote, nom, sens, groupe, vue: new Ressort(0, 3.2, 0.62) });
      }
    }
  }

  /** mains : { left, right }, la pose de chaque main si elle a eu le temps de s'installer, sinon null. */
  avancer(dt, mains) {
    for (const { cote, nom, sens, groupe, vue } of this.tenus) {
      const pose = mains[cote], k = vue.pas(pose?.objet === nom ? 1 : 0, dt);
      groupe.visible = k > 0.02;
      groupe.scale.setScalar(Math.max(k, 0.02) * this.taille);
      if (pose?.objet === nom) groupe.quaternion.setFromAxisAngle(v3(1, 0, 0), sens * (pose.tourne ?? 0));
    }
  }
}
