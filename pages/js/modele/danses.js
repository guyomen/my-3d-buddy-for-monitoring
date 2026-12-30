// Les danses de MikuMikuDance (.vmd), adaptées à un modèle VRM. Aucune n'est fournie : chacun ajoute les siennes.
//
// Un .vmd fait tourner les os d'un modèle MMD, bras à demi baissés au repos ; un VRM les a en croix. On calcule donc où pointe chaque os
// dans l'espace, puis on l'écrit pour le VRM. Les pieds sont des cibles : les jambes suivent, à la taille du modèle.
// Repère : celui de squelette.js. L'axe z d'un .vmd est à l'envers.
import * as THREE from "three";
import { resoudreJambe, v3 } from "./squelette.js";

const Q4 = THREE.Quaternion, IMAGES = 30;                      // un .vmd compte en trentièmes de seconde
const PAS_TRAJET = 0.1, LISSAGE = 0.7, GARDE = 0.2;           // secondes, secondes, et la part du trajet qu'on garde
const COTES = [["left", "左", 1], ["right", "右", -1]];
// Le squelette de référence, celui de la Miku de MMD : hauteurs du centre, de la taille, des cuisses et des chevilles
const REF = { centre: 8, taille: 13.3, cuisse: 10.75, cheville: 1.34, ecartCuisse: 0.8, ecartPied: 0.88, bras: 31.5, avant: 40 };
const DOIGTS = { Index: "人指", Middle: "中指", Ring: "薬指", Little: "小指" };
const VOYELLES = { "あ": "aa", "い": "ih", "う": "ou", "え": "ee", "お": "oh" };

// Une cheville ne se plie pas dans tous les sens : au plus, en radians, le tibia penché vers le pied, la pointe tendue, le pied tourné, et
// basculé sur sa tranche
const CHEVILLE = { flexion: 0.56, pointe: 0.95, tourne: 0.6, bascule: 0.38 };
const POINTE = { bas: 1.34, devant: 1.35 };                    // de la cheville à la pointe du pied, sur la Miku de MMD
const _e = new THREE.Euler();

/** Une courbe de Bézier de (0, 0) à (1, 1), réglée par deux points, en parts de 127. */
function courbe(x1, y1, x2, y2, x) {
  if (x1 === y1 && x2 === y2) return x;
  let a = 0, b = 1, t = x;
  for (let i = 0; i < 14; i++) {
    const px = 3 * (1 - t) ** 2 * t * x1 + 3 * (1 - t) * t * t * x2 + t ** 3;
    if (px < x) a = t; else b = t;
    t = (a + b) / 2;
  }
  return 3 * (1 - t) ** 2 * t * y1 + 3 * (1 - t) * t * t * y2 + t ** 3;
}

/** Lit un fichier .vmd : { os, visage, duree }, des pistes rangées par nom, et la durée en secondes. */
export function lireVmd(octets) {
  const vue = new DataView(octets), sjis = new TextDecoder("shift-jis"), brut = new Uint8Array(octets);
  const texte = (p, n) => { const b = brut.subarray(p, p + n), fin = b.indexOf(0); return sjis.decode(fin < 0 ? b : b.subarray(0, fin)); };
  const entete = texte(0, 30);
  if (!entete.startsWith("Vocaloid Motion Data")) throw new Error("ce fichier n'est pas une danse .vmd");
  let p = entete.includes("0002") ? 50 : 40, fin = 0;
  const pistes = (taille, lire) => {
    const par = new Map(), n = p + 4 <= vue.byteLength ? vue.getUint32(p, true) : 0;
    p += 4;
    if (p + n * taille > vue.byteLength) throw new Error("ce fichier .vmd est incomplet");
    for (let i = 0; i < n; i++, p += taille) {
      const nom = texte(p, 15), image = vue.getUint32(p + 15, true);
      if (!par.has(nom)) par.set(nom, []);
      par.get(nom).push({ image, ...lire(p + 19) });
      fin = Math.max(fin, image);
    }
    for (const piste of par.values()) piste.sort((a, b) => a.image - b.image);
    return par;
  };
  const f = (q) => vue.getFloat32(q, true);
  const os = pistes(111, (q) => ({
    place: v3(f(q), f(q + 4), -f(q + 8)), tour: new Q4(-f(q + 12), -f(q + 16), f(q + 20), f(q + 24)).normalize(),
    courbes: [0, 1, 2, 3].map((axe) => [0, 4, 8, 12].map((k) => brut[q + 28 + axe + k] / 127)),
  }));
  const duree = fin / IMAGES, visage = pistes(23, (q) => ({ poids: f(q) }));      // un clignement après la fin ne la prolonge pas
  return { os, visage, duree };
}

/** Les deux images clés autour de cet instant, et où on en est entre les deux. */
function autour(piste, image) {
  let a = 0, b = piste.length - 1;
  while (a < b) { const m = (a + b + 1) >> 1; if (piste[m].image <= image) a = m; else b = m - 1; }
  const avant = piste[a], apres = piste[a + 1] ?? avant;
  return [avant, apres, apres.image > avant.image ? THREE.MathUtils.clamp((image - avant.image) / (apres.image - avant.image), 0, 1) : 0];
}

/** Une danse, prête pour un modèle ; m : ses mesures. */
export class Danse {
  constructor(vmd, m, os) {
    Object.assign(this, vmd);
    this.pistes = vmd.os; this.m = m; this.presents = os;
    this.echelle = (m.J1 + m.J2) / (REF.cuisse - REF.cheville);
    const incline = (angle, s) => new Q4().setFromAxisAngle(v3(0, 0, 1), -s * THREE.MathUtils.degToRad(angle));
    this.bras = COTES.map(([, , s]) => incline(REF.bras, s)); this.avant = COTES.map(([, , s]) => incline(REF.avant, s));
    this.monde = {};                                           // l'orientation de chaque os dans l'espace, à cet instant
    // Danse sans cibles pour les pieds : les jambes sont alors données os par os
    const cles = (nom) => this.pistes.get(nom)?.length ?? 0;
    this.trajet = this.suivreLeTrajet();
    this.libres = COTES.map(([, k]) => cles(`${k}足ＩＫ`) + cles(`${k}足IK`) < 2 && cles(`${k}ひざ`) > 1);
  }

  /** L'os à cet instant : { place, tour }, sans mouvement s'il n'est pas dans la danse. */
  lire(nom) {
    const piste = this.pistes.get(nom);
    if (!piste) return { place: v3(0, 0, 0), tour: new Q4() };
    const [a, b, u] = autour(piste, this.image), [x, y, z, r] = b.courbes.map((c) => courbe(...c, u));
    return { place: v3(a.place.x + (b.place.x - a.place.x) * x, a.place.y + (b.place.y - a.place.y) * y, a.place.z + (b.place.z - a.place.z) * z), tour: a.tour.clone().slerp(b.tour, r) };
  }

  /** Une danse traverse une scène ; ici, il n'y a que la place d'un personnage. On retire son trajet, lissé, en n'en gardant qu'un peu. */
  suivreLeTrajet() {
    const n = Math.ceil(this.duree / PAS_TRAJET) + 2, brut = [], large = Math.ceil(2.5 * LISSAGE / PAS_TRAJET);
    for (let i = 0; i < n; i++) {
      this.image = i * PAS_TRAJET * IMAGES;
      brut.push(["全ての親", "センター", "グルーブ"].reduce((v, nom) => v.add(this.lire(nom).place), v3(0, 0, 0)).setY(0));
    }
    return brut.map((_, i) => {
      const somme = v3(0, 0, 0); let poids = 0;
      for (let k = -large; k <= large; k++) { const g = Math.exp(-0.5 * (k * PAS_TRAJET / LISSAGE) ** 2); poids += g; somme.addScaledVector(brut[THREE.MathUtils.clamp(i + k, 0, n - 1)], g); }
      return somme.multiplyScalar((GARDE - 1) * this.echelle / poids);
    });
  }

  /** De combien la ramener au centre, à cet instant. */
  retour(t) {
    const x = t / PAS_TRAJET, i = Math.min(Math.floor(x), this.trajet.length - 2);
    return this.trajet[i].clone().lerp(this.trajet[i + 1], Math.min(1, x - i));
  }

  /** Remplit quats (rotations de chaque os du VRM, par rapport à son parent) et rend la place du bassin. t en secondes. */
  poser(t, quats) {
    this.image = t * IMAGES;
    const { m, echelle: e, monde } = this, retour = this.retour(t), tour = (...noms) => noms.reduce((q, nom) => q.multiply(this.lire(nom).tour), new Q4());
    const met = (nom, parent, q) => {
      if (!this.presents[nom]) return parent;
      monde[nom] = q;
      quats[nom]?.copy(monde[parent]).invert().multiply(q);
      return nom;
    };
    const mere = this.lire("全ての親"), centre = this.lire("センター"), groove = this.lire("グルーブ"), rein = this.lire("腰");
    const C = mere.tour.clone().multiply(centre.tour).multiply(groove.tour).multiply(rein.tour);
    const L = C.clone().multiply(this.lire("下半身").tour), U = C.clone().multiply(this.lire("上半身").tour), U2 = U.clone().multiply(this.lire("上半身2").tour);
    monde.hips = L; quats.hips.copy(L);

    // Le bassin : la danse déplace le centre, puis il tourne autour de la taille
    const deplacement = mere.place.clone().add(centre.place).add(groove.place).add(rein.place).multiplyScalar(e);
    const taille = v3(0, m.cuisse.y + (REF.taille - REF.cuisse) * e, m.hanches.z), sol = v3(0, m.cuisse.y + (REF.centre - REF.cuisse) * e, m.hanches.z);
    const bassin = m.hanches.clone().sub(taille).applyQuaternion(L).add(taille.clone().sub(sol).applyQuaternion(C)).add(sol).add(deplacement).add(retour);

    // Le dos : ses deux ou trois os se partagent la torsion
    let haut = "hips";
    const dos = ["spine", "chest", "upperChest"].filter((nom) => this.presents[nom]);
    dos.forEach((nom, i) => { const k = (i + 1) / dos.length; haut = met(nom, haut, k <= 0.5 ? L.clone().slerp(U, k * 2) : U.clone().slerp(U2, k * 2 - 1)); });
    const tronc = haut, cou = U2.clone().multiply(this.lire("首").tour);
    met("head", met("neck", tronc, cou), cou.clone().multiply(this.lire("頭").tour));

    COTES.forEach(([cote, k, s], i) => {
      const epaule = U2.clone().multiply(tour(`${k}肩P`, `${k}肩`)), bras = epaule.clone().multiply(tour(`${k}腕`, `${k}腕捩`));
      const avant = bras.clone().multiply(tour(`${k}ひじ`, `${k}手捩`)), main = avant.clone().multiply(this.lire(`${k}手首`).tour);
      const q = met(`${cote}Shoulder`, tronc, epaule);
      met(`${cote}UpperArm`, q, bras.multiply(this.bras[i])); met(`${cote}LowerArm`, `${cote}UpperArm`, avant.multiply(this.avant[i])); met(`${cote}Hand`, `${cote}LowerArm`, main.multiply(this.avant[i]));
      const plier = (nom, os) => quats[nom]?.copy(this.avant[i]).invert().multiply(this.lire(os).tour).multiply(this.avant[i]);
      for (const [doigt, os] of Object.entries(DOIGTS)) ["Proximal", "Intermediate", "Distal"].forEach((ph, j) => plier(`${cote}${doigt}${ph}`, `${k}${os}${"１２３"[j]}`));
      ["Metacarpal", "Proximal", "Distal"].forEach((ph, j) => plier(`${cote}Thumb${ph}`, `${k}親指${"０１２"[j]}`));

      const cuisse = tour(`${k}足`).premultiply(L);
      if (this.libres[i]) {
        const tibia = cuisse.clone().multiply(this.lire(`${k}ひざ`).tour);
        met(`${cote}UpperLeg`, "hips", cuisse); met(`${cote}LowerLeg`, `${cote}UpperLeg`, tibia);
        met(`${cote}Foot`, `${cote}LowerLeg`, tibia.clone().multiply(this.lire(`${k}足首`).tour));
        return;
      }
      const ik = this.lire(this.pistes.has(`${k}足ＩＫ`) ? `${k}足ＩＫ` : `${k}足IK`), pointe = this.lire(`${k}つま先ＩＫ`).place;
      const cheville = v3(s * REF.ecartPied, 0, 0).add(ik.place).applyQuaternion(mere.tour).add(mere.place).multiplyScalar(e).add(retour);
      cheville.x += s * (m.cuisse.x - REF.ecartCuisse * e); cheville.y += m.cheville.y; cheville.z += m.cheville.z;
      // La danse place aussi la pointe du pied. Derrière la cheville, c'est un demi-tour ou une pointe tendue vers le bas : le sens du corps
      // le dit. Le pied pivote et se lève, sans basculer sur sa tranche ; plus il est posé, plus il reste à plat
      const vers = v3(pointe.x, pointe.y - POINTE.bas, POINTE.devant + pointe.z).applyQuaternion(ik.tour).applyQuaternion(mere.tour);
      const face = v3(0, 0, 1).applyQuaternion(L).setY(0).normalize().add(v3(0, 0, 1).applyQuaternion(cuisse).setY(0)), corps = Math.atan2(face.x, face.z);
      vers.applyAxisAngle(v3(0, 1, 0), -corps);
      const pose = 1 - THREE.MathUtils.smoothstep((cheville.y - m.cheville.y) / m.sommet, 0.01, 0.05), tourne = Math.atan2(vers.x, Math.max(vers.z, 0.6));
      const leve = Math.atan2(POINTE.bas, POINTE.devant) - Math.atan2(-vers.y, vers.x * Math.sin(tourne) + vers.z * Math.cos(tourne)), cap = corps + tourne;
      const pied = new Q4().setFromEuler(_e.set(-THREE.MathUtils.lerp(leve, Math.min(leve, 0.12), pose), cap, 0, "YXZ"));
      const hanche = v3(s * m.cuisse.x, m.cuisse.y, m.cuisse.z).sub(m.hanches).applyQuaternion(L).add(bassin);
      // Le genou va vers là où pointent la cuisse et le pied
      const genou = v3(0, 0, 1).applyQuaternion(cuisse).add(v3(Math.sin(cap), 0, Math.cos(cap)).multiplyScalar(1.6)).add(v3(0, 0, 0.2).applyQuaternion(L));
      let j = resoudreJambe(m, hanche, cheville, genou);
      // Trop accroupie pour garder le talon au sol, elle le décolle : le pied tourne autour de sa pointe, et la jambe suit
      const bout = v3(0, -m.cheville.y, 0.75 * m.pas.pointe * m.sommet);
      for (let n = 0; n < 4; n++) {
        const trop = -CHEVILLE.flexion - _e.setFromQuaternion(j.tibia.clone().invert().multiply(pied), "YXZ").x;
        if (trop < 0.01) break;
        cheville.addScaledVector(bout.clone().applyQuaternion(pied), pose);
        pied.multiply(new Q4().setFromAxisAngle(v3(1, 0, 0), trop));
        cheville.addScaledVector(bout.clone().applyQuaternion(pied), -pose);
        j = resoudreJambe(m, hanche, cheville, genou);
      }
      _e.setFromQuaternion(j.tibia.clone().invert().multiply(pied), "YXZ");
      const borne = (a, bas, haut) => THREE.MathUtils.clamp(a, bas, haut);
      _e.set(borne(_e.x, -CHEVILLE.flexion, CHEVILLE.pointe), borne(_e.y, -CHEVILLE.tourne, CHEVILLE.tourne), borne(_e.z, -CHEVILLE.bascule, CHEVILLE.bascule), "YXZ");
      pied.copy(j.tibia).multiply(new Q4().setFromEuler(_e));
      met(`${cote}UpperLeg`, "hips", j.cuisse); met(`${cote}LowerLeg`, `${cote}UpperLeg`, j.tibia); met(`${cote}Foot`, `${cote}LowerLeg`, pied);
    });
    return bassin;
  }

  /** Le visage à cet instant : { voyelles, clin, rire }, de 0 à 1 ; clin : null si la danse n'en dit rien. */
  visageA(t) {
    const poids = (nom) => { const piste = this.visage.get(nom); if (!piste) return 0; const [a, b, u] = autour(piste, t * IMAGES); return a.poids + (b.poids - a.poids) * u; };
    const suivi = (nom) => (this.visage.get(nom)?.length ?? 0) > 1;
    return {
      voyelles: Object.keys(VOYELLES).some(suivi) ? Object.fromEntries(Object.entries(VOYELLES).map(([nom, v]) => [v, poids(nom)])) : null,
      clin: suivi("まばたき") ? poids("まばたき") : null, rire: poids("笑い"),
    };
  }
}
