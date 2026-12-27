// Le corps d'un modèle VRM : les poses et les mouvements de chaque humeur. Adapté de my-3d-friend-for-school, du même auteur.
//
// Les bras sont décrits par des cibles (« la main contre la joue ») et non par des angles, d'après les mesures du modèle : la même
// pose convient à tous. Repère : voir squelette.js. Pour un VRM 0.x, les rotations sont converties en les écrivant sur les os.
import * as THREE from "three";
import { VRMSpringBoneJoint } from "@pixiv/three-vrm";
import { MAINS, Ressort, TAU, flot, hasard, mesurer, poserDoigts, resoudreBras, v3 } from "./squelette.js";
import { RESSORTS_AJOUTES, Visage } from "./visage.js";

const Q4 = THREE.Quaternion, X = v3(1, 0, 0), Z = v3(0, 0, 1), BAS = v3(0, -1, 0), PAS = 1 / 60;
const { clamp, smoothstep, degToRad: rad } = THREE.MathUtils;
const _q = new Q4(), _q2 = new Q4(), _e = new THREE.Euler();

// Pose d'un bras, écrite pour le gauche et reflétée pour le droit. m : mesures ; t : temps ; i : 0 à gauche, 1 à droite.
const POSES = {
  repos(m) {
    const a = rad(m.repos), b = rad(m.repos * 0.45);
    const main = m.E.clone().add(v3(m.L1 * Math.sin(a) + m.L2 * Math.sin(b), -m.L1 * Math.cos(a) - m.L2 * Math.cos(b) * 0.985, m.B * 0.09));
    return { main, coude: v3(0.35, 0, -1), doigts: v3(Math.sin(b) * 0.7, -1, 0.14), paume: v3(-1, -0.1, -0.25), forme: "souple" };
  },
  coucou(m, t) {
    const o = Math.sin(t * TAU * 1.75), x = Math.max(m.E.x + 0.5 * m.B, m.joue + 0.2 * m.B);
    return {
      main: v3(x + o * 0.09 * m.B, m.E.y + 0.36 * m.B - Math.abs(o) * 0.015 * m.B, m.E.z + 0.34 * m.B),
      coude: v3(0.75, -1, -0.1), doigts: v3(0.08 + o * 0.42, 1, 0.08), paume: v3(-0.12, 0, 1), forme: "ouverte",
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
  joue(m, t, i) {
    return {
      main: v3(m.joue + 0.05 * m.B, m.menton - 0.35 * m.paume + 0.01 * m.B * Math.sin(t * 2 + i), m.tete.z + 0.3 * (m.faceZ - m.tete.z) + 0.1 * m.B),
      coude: v3(0.8, -1, 0.15), doigts: v3(-0.2, 1, -0.1), paume: v3(-1, 0, 0.1), forme: "plate",
    };
  },
  agite(m, t, i) {
    const o = Math.sin(t * TAU * 2.1 + i * 0.6);
    return {
      main: v3(Math.max(m.E.x + 0.5 * m.B, m.joue + 0.1 * m.B) + o * 0.07 * m.B, m.E.y + 0.6 * m.B, m.E.z + 0.22 * m.B),
      coude: v3(1, -0.35, -0.1), doigts: v3(0.22 + o * 0.3, 1, 0.05), paume: v3(-0.35, 0, 1), forme: "ouverte",
    };
  },
  menton(m) {
    return {
      main: v3(0.17 * m.B, m.menton - 0.62 * m.paume, m.faceZ + 0.1 * m.B),
      coude: v3(0.55, -1, 0.1), doigts: v3(-0.42, 1, -0.12), paume: v3(-0.35, -0.1, -1), forme: "index",
    };
  },
};

const bosse = (t, a, d) => { const u = (t - a) / d; return u > 0 && u < 1 ? 4 * u * (1 - u) : 0; };

// Ce que joue chaque humeur. f : vivacité ; d / g : poses du bras droit (à gauche de l'écran) et du gauche ; recul : la caméra
// s'éloigne pour garder les bras dans l'image ; corps(t, k, s) complète l'état du corps, k étant le poids du mouvement.
const ACTIONS = {
  repos: {                                                    // elle s'endort debout : la tête tombe, puis se redresse
    f: 0.7, visage: "neutre", yeux: 1,
    corps(t, k, s) {
      const u = (t % 8) / 8, chute = u < 0.86 ? smoothstep(u, 0.1, 0.86) : 1 - smoothstep(u, 0.86, 0.93);
      s.tete.x += k * (0.16 + 0.26 * chute); s.tete.z += k * 0.1; s.buste.x += k * (0.03 + 0.05 * chute); s.epaules[0] -= k * 0.05; s.epaules[1] -= k * 0.05;
    },
  },
  tranquille: { f: 1.4, visage: "content" },
  coucou: {
    duree: 2.5, f: 2, d: "coucou", plier: true, visage: "content",
    corps(t, k, s) { s.tete.z += k * (0.09 + 0.03 * Math.sin(t * TAU * 0.87)); s.buste.z += k * 0.035; s.epaules[1] += k * 0.12; },
  },
  occupe: {                                                   // elle danse, plus vite quand le PC travaille plus
    f: 1.8, d: "danse", g: "danse", visage: "content", rythme: (energie) => 0.7 + 0.8 * energie,
    corps(t, k, s) {
      const o = Math.sin(t * TAU);
      s.appui += k * 1.6 * Math.sin(t * Math.PI); s.tete.z += k * 0.09 * Math.sin(t * Math.PI + 0.5); s.tete.x += k * 0.035 * o;
      s.pli += k * 0.02 * (1 - Math.cos(t * TAU * 2)) / 2; s.buste.y += k * 0.09 * o;
    },
  },
  attention: {
    f: 1.7, d: "joue", g: "joue", visage: "triste",
    corps(t, k, s) { s.tete.y += k * 0.22 * flot(t * 1.6, 0.5); s.tete.x += k * 0.07; s.buste.x += k * 0.04; s.buste.z += k * 0.03 * Math.sin(t * 2.2); s.epaules[0] += k * 0.12; s.epaules[1] += k * 0.12; },
  },
  alerte: {
    f: 2.3, d: "agite", g: "agite", plier: true, recul: 1, visage: "surprise",
    corps(t, k, s) {
      const u = t % 1.15;                                     // élan, saut, réception
      s.saut += k * 0.06 * bosse(u, 0.3, 0.42); s.pli += k * (0.04 * bosse(u, 0, 0.32) + 0.03 * bosse(u, 0.7, 0.32));
      s.tete.y += k * 0.12 * Math.sin(t * TAU * 1.3); s.tete.x -= k * 0.06; s.epaules[0] += k * 0.2; s.epaules[1] += k * 0.2;
    },
  },
  deconnecte: {
    f: 1.6, d: "menton", visage: "reflexion", regard: [0.5, 0.6],
    corps(t, k, s) { s.tete.z -= k * (0.08 + 0.02 * Math.sin(t * 1.9)); s.tete.x += k * 0.02; s.tete.y += k * 0.12 * flot(t * 0.9, 1); s.buste.z -= k * 0.03; s.epaules[1] += k * 0.05; },
  },
};

const COTES = [["left", "g", 0], ["right", "d", 1]];
const OS_BUSTE = ["spine", "chest", "upperChest", "neck", "head", "leftShoulder", "rightShoulder"];

export class Corps {
  constructor(vrm) {
    this.vrm = vrm;
    this.v0 = vrm.meta?.metaVersion === "0";
    this.mesures = mesurer(vrm);
    this.visage = new Visage(vrm);
    this.os = {};
    for (const nom of Object.keys(vrm.humanoid.humanBones)) this.os[nom] = vrm.humanoid.getNormalizedBoneNode(nom);
    this.hanchesRepos = this.os.hips.position.clone();
    this.t = hasard(0, 50);
    this.couches = [];                                        // mouvements en cours ; les précédents s'effacent en fondu
    this.appui = new Ressort(0, 0.32, 1); this.appuiCible = 0; this.prochainAppui = 3;
    this.fermeture = new Ressort(0, 0.9, 1);
    this.clin = { debut: -1, prochain: 1.5 };
    this.lacet = new Ressort(0, 1.3, 1); this.tangage = new Ressort(0, 1.3, 1);
    this.quats = {};
    for (const [c] of COTES) for (const s of ["UpperArm", "LowerArm", "Hand", "UpperLeg", "LowerLeg", "Foot"]) this.quats[c + s] = new Q4();
    for (const n of ["hips", ...OS_BUSTE]) this.quats[n] = new Q4();
    this.formes = {};
    for (const [c] of COTES) for (const f of Object.keys(MAINS)) this.formes[c + f] = poserDoigts(c, f, {});
    this.doigts = Object.fromEntries(COTES.map(([c]) => [c, Object.keys(this.formes[`${c}souple`]).filter((n) => this.os[n])]));
    for (const [c] of COTES) for (const n of this.doigts[c]) this.quats[n] = new Q4();
    this.ik = { haut: new Q4(), avant: new Q4(), main: new Q4() };
    this.reste = 0;
    this.reglerRessorts();
    // Ces modèles ne tournent les yeux que d'un neuvième de l'angle visé : l'amplitude maximale est atteinte dès 24°
    for (const n of ["HorizontalInner", "HorizontalOuter", "VerticalDown", "VerticalUp"]) {
      const r = vrm.lookAt?.applier?.[`rangeMap${n}`];
      if (r) r.inputMaxValue = Math.min(r.inputMaxValue, 24);
    }
  }

  /** Mèches et vêtements. */
  reglerRessorts() {
    const g = this.vrm.springBoneManager, h = this.vrm.humanoid, bras = new Set(), cheveux = new Set();
    if (!g) return;
    for (const [c] of COTES) for (const n of ["UpperArm", "LowerArm", "Hand"]) h.getRawBoneNode(c + n)?.traverse((o) => bras.add(o));
    h.getRawBoneNode("head")?.traverse((o) => cheveux.add(o));
    // Les bras ne repoussent pas les cheveux : sinon les couettes s'envolent quand elle lève la main
    for (const j of g.joints) {
      if (cheveux.has(j.bone)) j.colliderGroups = j.colliderGroups.filter((k) => !k.colliders.some((c) => bras.has(c) || bras.has(c.parent)));
    }
    const ajouts = RESSORTS_AJOUTES[this.visage.nom];
    if (!ajouts) return;
    this.vrm.scene.traverse((o) => {
      const r = ajouts.find(([motif]) => motif.test(o.name));
      if (r && o.isBone) g.addJoint(new VRMSpringBoneJoint(o, o.children[0] ?? null, { stiffness: r[1], dragForce: r[2], gravityPower: 0, hitRadius: 0 }));
    });
    g.setInitState();
  }

  jouer(nom) {
    const def = ACTIONS[nom];
    for (const c of this.couches) c.duree = Math.min(c.duree, c.t);
    // Le bras mène, l'avant-bras puis la main suivent. Bras levés : le coude se plie d'abord, pour monter devant soi
    const [bras, avant] = def.plier ? [0.85, 1.9] : [1, 0.88];
    this.couches.push({
      nom, def, t: 0, phase: 0, duree: def.duree ?? Infinity, k: 0,
      corps: new Ressort(0, def.f, 1), bras: new Ressort(0, def.f * bras, 0.82), avant: new Ressort(0, def.f * avant, 0.82), main: new Ressort(0, def.f * 0.76, 0.9),
    });
  }

  get action() { return this.couches.at(-1); }

  /** etat : { energie, reduit (mouvements réduits), regard: { x, y } (angles vers le point regardé) }. */
  avancer(dt, etat) {
    this.t += dt;
    const { mesures: m, t } = this, calme = etat.reduit ? 0.3 : 1;
    const s = { tete: v3(0, 0, 0), buste: v3(0, 0, 0), epaules: [0, 0], saut: 0, pli: 0, appui: 0, recul: 0 };

    // Vie au repos : respiration, balancement, changement de jambe d'appui
    const souffle = Math.sin(t * TAU * 0.24 + 0.4 * Math.sin(t * 0.31));
    s.buste.x -= 0.014 * souffle; s.tete.x += 0.008 * souffle; s.epaules[0] += 0.016 * souffle; s.epaules[1] += 0.016 * souffle;
    if (t > this.prochainAppui) {
      this.prochainAppui = t + hasard(5, 11);
      this.appuiCible = Math.random() < 0.22 ? 0 : -Math.sign(this.appuiCible || Math.random() - 0.5) * hasard(0.55, 1);
    }
    s.appui = this.appui.pas(this.appuiCible * calme, dt) + 0.12 * calme * flot(t * 0.75, 0);
    s.tete.z += 0.03 * calme * flot(t * 0.5, 1.1); s.tete.y += 0.03 * calme * flot(t * 0.55, 3.3); s.tete.x += 0.012 * calme * flot(t * 0.7, 5.1);

    for (const c of this.couches) {
      c.t += dt;
      c.phase += dt * (c.def.rythme?.(etat.energie) ?? 1) * (etat.reduit ? 0.4 : 1);
      const actif = c.t < c.duree ? 1 : 0;
      c.k = c.corps.pas(actif, dt); c.kb = c.bras.pas(actif, dt); c.ka = c.avant.pas(actif, dt); c.km = c.main.pas(actif, dt);
      c.def.corps?.(c.phase, c.k * (etat.reduit ? 0.5 : 1), s);
      s.recul += (c.def.recul ?? 0) * c.k;
    }
    this.couches = this.couches.filter((c) => c.t < c.duree || Math.max(...[c.k, c.kb, c.ka, c.km].map(Math.abs)) > 0.004);
    if (etat.reduit) s.saut = 0;
    s.saut *= m.sommet; s.pli *= m.sommet;

    // La tête fait une partie du chemin vers le point regardé, les yeux le reste
    s.tete.x -= this.tangage.pas(clamp(etat.regard.y, -0.3, 0.3) * 0.5, dt);
    s.tete.y += this.lacet.pas(clamp(etat.regard.x, -0.6, 0.6) * 0.55, dt);

    this.poserCorps(s);
    this.poserBras(calme);
    for (const nom in this.quats) {
      const os = this.os[nom], q = this.quats[nom];
      if (os && this.v0) os.quaternion.set(-q.x, q.y, -q.z, q.w); else os?.quaternion.copy(q);
    }
    this.recul = s.recul;
    const { def } = this.action;
    this.visage.avancer(dt, def.visage, Math.max(this.clignement(), this.fermeture.pas(def.yeux ?? 0, dt)));

    const { humanoid, lookAt, nodeConstraintManager, springBoneManager, materials } = this.vrm;
    humanoid.update();
    lookAt?.update(dt);
    nodeConstraintManager?.update();
    // Les ressorts avancent par pas fixes : même allure quel que soit le nombre d'images par seconde
    for (this.reste = Math.min(this.reste + dt, 0.1); this.reste >= PAS - 1e-4; this.reste -= PAS) springBoneManager?.update(PAS);
    for (const matiere of materials ?? []) matiere.update?.(dt);
  }

  clignement() {
    const c = this.clin;
    if (c.debut < 0 && this.t > c.prochain) c.debut = this.t;
    const u = this.t - c.debut;
    if (c.debut < 0) return 0;
    if (u > 0.23) { c.debut = -1; c.prochain = this.t + hasard(1.7, 6.2); return 0; }
    return u < 0.1 ? smoothstep(u, 0, 0.07) : 1 - smoothstep(u, 0.1, 0.23);
  }

  poserCorps(s) {
    const m = this.mesures, q = this.quats, roulis = s.appui * 0.035;       // le bassin s'incline, le buste compense
    const met = (nom, x, y, z) => q[nom].setFromEuler(_e.set(x, y, z, "YXZ"));
    const etages = this.os.upperChest ? [["spine", 0.35], ["chest", 0.35], ["upperChest", 0.3]] : this.os.chest ? [["spine", 0.45], ["chest", 0.55]] : [["spine", 1]];
    for (const [nom, k] of etages) met(nom, s.buste.x * k, s.buste.y * k, (s.buste.z - roulis * 1.5) * k);
    const tx = s.tete.x - s.buste.x * 0.6, ty = s.tete.y - s.buste.y * 0.7, tz = s.tete.z - s.buste.z * 0.4 + roulis * 0.4;
    met("neck", tx * 0.4, ty * 0.4, tz * 0.4); met("head", tx * 0.6, ty * 0.6, tz * 0.6);
    met("leftShoulder", 0, 0, s.epaules[0]); met("rightShoulder", 0, 0, -s.epaules[1]);

    // Bassin, puis jambes par cinématique inverse : les pieds restent au sol
    const dx = s.appui * m.sommet * 0.012, dy = -0.004 * m.sommet - s.pli + s.saut;
    const hanches = this.os.hips.position.copy(this.hanchesRepos);
    hanches.x += this.v0 ? -dx : dx; hanches.y += dy;
    met("hips", s.pli * 0.4 / m.sommet, s.buste.y * -0.15, roulis);
    _q2.copy(q.hips).invert();
    for (const [cote, , i] of COTES) {
      const c = i ? -1 : 1;
      const haut = v3(c * m.cuisse.x, m.cuisse.y, m.cuisse.z).sub(m.hanches).applyQuaternion(q.hips).add(m.hanches).add(v3(dx, dy, 0));
      const n = v3(c * m.cheville.x, m.cheville.y + s.saut, m.cheville.z).sub(haut), d = clamp(n.length(), m.J1 * 0.6, (m.J1 + m.J2) * 0.9995);
      n.normalize();
      const cosA = clamp((m.J1 ** 2 + d * d - m.J2 ** 2) / (2 * m.J1 * d), -1, 1), pole = Z.clone().addScaledVector(n, -n.z).normalize();
      const d1 = n.clone().multiplyScalar(cosA).addScaledVector(pole, Math.sqrt(1 - cosA * cosA)), d2 = n.clone().multiplyScalar(d).addScaledVector(d1, -m.J1).normalize();
      const cuisse = new Q4().setFromUnitVectors(BAS, d1), tibia = new Q4().setFromUnitVectors(BAS, d2);
      q[`${cote}UpperLeg`].copy(_q2).multiply(cuisse);
      q[`${cote}LowerLeg`].copy(cuisse).invert().multiply(tibia);
      q[`${cote}Foot`].copy(tibia).invert().multiply(_q.setFromAxisAngle(X, clamp(s.saut / m.sommet * 6, 0, 0.5)));
    }
  }

  poserBras(calme) {
    const m = this.mesures, q = this.quats, { ik, t } = this;
    for (const [cote, cle, i] of COTES) {
      const melanger = (pose, kb, ka, km) => {
        resoudreBras(m, pose, cle === "d", ik);
        q[`${cote}UpperArm`].slerp(ik.haut, kb); q[`${cote}LowerArm`].slerp(ik.avant, ka); q[`${cote}Hand`].slerp(ik.main, km);
        for (const n of this.doigts[cote]) q[n].slerp(this.formes[cote + pose.forme][n], clamp(km, 0, 1));
      };
      const repos = POSES.repos(m);
      repos.main.x += m.B * 0.012 * calme * flot(t * 0.8, 1 + i * 2); repos.main.z += m.B * 0.025 * calme * flot(t * 0.65, 4 + i * 3);
      melanger(repos, 1, 1, 1);
      for (const c of this.couches) if (c.def[cle]) melanger(POSES[c.def[cle]](m, c.phase, i), c.kb, c.ka, c.km);
      q[`${cote}UpperArm`].premultiply(_q.copy(q[`${cote}Shoulder`]).invert());       // les cibles ne suivent pas l'épaule
    }
  }
}
