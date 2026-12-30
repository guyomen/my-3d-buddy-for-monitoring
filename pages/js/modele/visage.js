// Le visage d'un modèle VRM. Adapté de my-3d-friend-for-school, du même auteur.
//
// Chaque expression mélange des déformations (par nom, ou par numéro quand le fichier n'expose pas les noms) en trois groupes :
// sourcils, yeux (effacés pendant un clignement) et bouche (effacée pendant qu'elle parle). `ferme` : à quel point les yeux sont déjà
// fermés. Seules « joie » et « surprise » ouvrent la bouche : entrouverte à longueur de journée, elle a l'air bizarre.
import { MathUtils } from "three";
import { VRMExpression, VRMExpressionMorphTargetBind } from "@pixiv/three-vrm";

const VROID = { clin: { Fcl_EYE_Close: 1 } };

const VISAGES = {
  // « happy » tire la langue et « blink » est vide dans ce fichier : tout est recomposé ici.
  sansNoms: {
    clin: { 27: 1, 28: 1 },
    humeurs: {
      neutre: { sourcils: { 19: 0.4 }, yeux: { 42: 0.2 }, bouche: { 14: 0.7 } },
      content: { sourcils: { 19: 1 }, yeux: { 42: 0.7 }, bouche: { 14: 1 } },
      joie: { sourcils: { 19: 1 }, yeux: { 25: 1, 26: 1 }, bouche: { 14: 1, 0: 0.75 }, ferme: 1 },
      reflexion: { sourcils: { 21: 0.6, 23: 0.7 }, yeux: {}, bouche: { 16: 0.7 } },
      surprise: { sourcils: { 21: 1 }, yeux: { 30: 0.9 }, bouche: { 2: 0.55 } },
      triste: { sourcils: { 18: 1 }, yeux: { 32: 0.3 }, bouche: { 16: 0.6 } },
      fache: { sourcils: { 20: 1 }, yeux: { 33: 0.7 }, bouche: { 16: 0.6, 17: 0.6 } },
    },
  },
  // Modèle chibi : c'est « Fun » qui ferme les yeux en souriant, « Joy » les ouvre grand.
  mini: {
    ...VROID,
    humeurs: {
      neutre: { sourcils: { Fcl_BRW_Fun: 0.4 }, yeux: {}, bouche: { Fcl_MTH_Fun: 0.8 } },
      content: { sourcils: { Fcl_BRW_Joy: 0.7 }, yeux: { Fcl_EYE_Joy: 0.6 }, bouche: { Fcl_MTH_Fun: 1 } },
      joie: { sourcils: { Fcl_BRW_Joy: 1 }, yeux: { Fcl_EYE_Fun: 1 }, bouche: { Fcl_MTH_Joy: 1 }, ferme: 1 },
      reflexion: { sourcils: { Fcl_BRW_Sorrow: 0.6 }, yeux: { Fcl_EYE_Sorrow: 0.3 }, bouche: { Fcl_MTH_Small: 0.55 } },
      surprise: { sourcils: { Fcl_BRW_Surprised: 1 }, yeux: { Fcl_EYE_Spread: 1 }, bouche: { Fcl_MTH_Surprised: 0.4, Fcl_MTH_O: 0.5 } },
      triste: { sourcils: { Fcl_BRW_Sorrow: 1 }, yeux: { Fcl_EYE_Sorrow: 1 }, bouche: { Fcl_MTH_Sorrow: 0.8 } },
      fache: { sourcils: { Fcl_BRW_Angry: 1 }, yeux: { Fcl_EYE_Angry: 0.8 }, bouche: { Fcl_MTH_Angry: 0.9 } },
    },
  },
  // Modèles VRoid : « Joy » ferme les yeux.
  vroid: {
    ...VROID,
    humeurs: {
      neutre: { sourcils: { Fcl_BRW_Joy: 0.5 }, yeux: {}, bouche: { Fcl_MTH_Fun: 0.7 } },
      content: { sourcils: { Fcl_BRW_Joy: 0.8 }, yeux: { Fcl_EYE_Fun: 0.8 }, bouche: { Fcl_MTH_Fun: 1 } },
      joie: { sourcils: { Fcl_BRW_Joy: 1 }, yeux: { Fcl_EYE_Joy: 1 }, bouche: { Fcl_MTH_Joy: 1 }, ferme: 1 },
      reflexion: { sourcils: { Fcl_BRW_Sorrow: 0.6 }, yeux: {}, bouche: { Fcl_MTH_Small: 0.6 } },
      surprise: { sourcils: { Fcl_BRW_Surprised: 1 }, yeux: { Fcl_EYE_Spread: 0.8 }, bouche: { Fcl_MTH_Surprised: 1 } },
      triste: { sourcils: { Fcl_BRW_Sorrow: 1 }, yeux: { Fcl_EYE_Sorrow: 0.9 }, bouche: { Fcl_MTH_Sorrow: 0.9 } },
      fache: { sourcils: { Fcl_BRW_Angry: 1 }, yeux: { Fcl_EYE_Angry: 0.8 }, bouche: { Fcl_MTH_Angry: 0.9 } },
    },
  },
  nt: {
    clin: { 'まばたき': 1 },
    humeurs: {
      neutre: { sourcils: { '困る': 0.12 }, yeux: {}, bouche: { 'い': 0.35 } },
      content: { sourcils: { '困る': 0.25 }, yeux: {}, bouche: { 'い': 0.35 } },
      joie: { sourcils: {}, yeux: { '笑い': 1 }, bouche: { 'ワ': 1 }, ferme: 1 },
      reflexion: { sourcils: { '困る': 0.6 }, yeux: {}, bouche: { 'う': 0.3 } },
      surprise: { sourcils: {}, yeux: {}, bouche: { 'お': 0.8 } },
      triste: { sourcils: { '困る': 1 }, yeux: { 'まばたき': 0.15 }, bouche: { '∧': 0.7 } },
      fache: { sourcils: { '怒り': 1 }, yeux: {}, bouche: { '∧': 0.8 } },
    },
  },
  // Modèle inconnu : expressions standard du VRM, à intensité prudente. Pas de « relaxed » : selon les modèles il ferme les yeux ou
  // fait apparaître un accessoire. « … bouche » et « sourire » : voir separerLaBouche.
  standard: {
    presets: true,
    clin: { blink: 1 },
    humeurs: {
      neutre: { sourcils: {}, yeux: {}, bouche: {} },
      content: { sourcils: {}, yeux: { happy: 0.3 }, bouche: { sourire: 0.5 } },
      joie: { sourcils: {}, yeux: { happy: 0.9 }, bouche: { "happy bouche": 0.9 }, ferme: 0.9 },
      reflexion: { sourcils: { sad: 0.15 }, yeux: {}, bouche: { "sad bouche": 0.15, ou: 0.15 } },
      surprise: { sourcils: { surprised: 0.7 }, yeux: {}, bouche: { "surprised bouche": 0.7, oh: 0.2 } },
      triste: { sourcils: { sad: 0.6 }, yeux: {}, bouche: { "sad bouche": 0.6 } },
      fache: { sourcils: { angry: 0.8 }, yeux: {}, bouche: { "angry bouche": 0.8 } },
    },
  },
};

// ---------------------------------------------------------------- la bouche
const VOYELLES = { a: "aa", e: "ee", i: "ih", o: "oh", u: "ou", y: "ih" };        // celles de sons.js, et leur nom dans un VRM
const OUVERTURE = 0.65;                        // à fond, une voyelle est un cri
const SOURIRE = "口角上げ";                     // les coins de la bouche relevés, sur beaucoup de modèles venus de MMD
const ENTROUVERTE = 0.12;                      // en parts d'un « a »

/** Ce que chaque point de la bouche fait pendant les voyelles : [géométrie -> { force, a }], a étant sa descente pendant un « a ». */
function mesurerLaBouche(g) {
  const zones = new Map();
  for (const nom of new Set(Object.values(VOYELLES))) for (const { primitives, index } of g.getExpression(nom)?.binds ?? []) for (const { geometry } of primitives ?? []) {
    const d = geometry.morphAttributes.position?.[index];
    if (!d) continue;
    if (!zones.has(geometry)) zones.set(geometry, { force: new Float32Array(d.count), a: new Float32Array(d.count) });
    const { force, a } = zones.get(geometry);
    for (let i = 0; i < d.count; i++) { force[i] += Math.hypot(d.getX(i), d.getY(i), d.getZ(i)); if (nom === "aa") a[i] += d.getY(i); }
  }
  for (const zone of zones.values()) zone.seuil = zone.force.reduce((m, x) => Math.max(m, x), 0) * 0.05;
  return zones;
}

/** part : combien de ces déformations est autour de la bouche ; ouvre : à quel point elles l'ouvrent, 1 pour un « a ». */
function etudier(liens, zones) {
  let dedans = 0, total = 0, vers = 0, norme = 0;
  for (const { primitives, index, weight } of liens) for (const { geometry } of primitives ?? []) {
    const d = geometry.morphAttributes.position?.[index], zone = zones.get(geometry);
    for (let i = 0; i < (d?.count ?? 0); i++) {
      const n = Math.hypot(d.getX(i), d.getY(i), d.getZ(i));
      total += n;
      if (!zone) continue;
      if (zone.force[i] > zone.seuil) dedans += n;
      vers += weight * d.getY(i) * zone.a[i]; norme += zone.a[i] ** 2;
    }
  }
  return { part: total ? dedans / total : 0, ouvre: norme ? vers / norme : 0 };
}

/** Met à part la bouche de « happy », « sad »… : sinon elle s'ajouterait aux voyelles. Et trouve un sourire qui la garde fermée. */
function separerLaBouche(g, maillages) {
  const zones = mesurerLaBouche(g), creer = (nom, liens, binaire = false) => {
    const e = new VRMExpression(nom);
    e.isBinary = binaire;
    for (const lien of liens) e.addBind(lien);
    g.registerExpression(e);
  };
  for (const e of g.expressions) e.overrideBlink = e.overrideMouth = "none";      // un sourire à 30 % empêcherait de cligner et de parler ; on dose ici
  for (const nom of ["happy", "sad", "angry", "surprised"]) {
    const e = g.getExpression(nom), liens = (e?.binds ?? []).filter((lien) => lien.primitives && etudier([lien], zones).part > 0.7);
    for (const lien of liens) e.deleteBind(lien);
    creer(`${nom} bouche`, liens, e?.isBinary);
  }
  const { binds } = g.getExpression("happy bouche"), doux = etudier(binds, zones).ouvre < ENTROUVERTE;
  creer("sourire", doux ? binds : maillages.filter((m) => SOURIRE in (m.morphTargetDictionary ?? {}))
    .map((m) => new VRMExpressionMorphTargetBind({ primitives: [m], index: m.morphTargetDictionary[SOURIRE], weight: 1 })));
  // Tout le visage dans une seule déformation, bouche ouverte comprise : mieux vaut ne pas sourire
  return etudier(g.getExpression("happy")?.binds ?? [], zones).ouvre < ENTROUVERTE;
}

// Un modèle sans aucun os « à ressort » : mèches, breloques et bas du manteau sont assouplis ici. [nom des os, où GLTFLoader remplace les espaces par « _ » ; raideur ; amorti]
export const RESSORTS_AJOUTES = {
  sansNoms: [
    [/\+HairB_L_D0/, 1.3, 0.35], [/\+HairS_[LR]_[ACD]0/, 1.1, 0.35],
    [/\+BagB_(L_A|[LR]_B)0/, 0.9, 0.3], [/joint_q_[0-4]_\d+$/, 2.2, 0.5],
  ],
};

function choisirVisage(vrm, morphs) {
  let meches = false;
  vrm.scene.traverse((o) => { meches ||= RESSORTS_AJOUTES.sansNoms[0][0].test(o.name); });
  if (meches && morphs.some((m) => m.morphTargetInfluences.length === 44)) return 'sansNoms';
  const noms = new Set(morphs.flatMap((m) => Object.keys(m.morphTargetDictionary ?? {})));
  if (noms.has('Fcl_EYE_Close')) return /siroki_nagi/.test(vrm.meta?.author ?? '') ? 'mini' : 'vroid';
  if (noms.has('まばたき') && noms.has('ワ') && noms.has('笑い')) return 'nt';
  return 'standard';
}

/** Expression et clignements, lissés. */
export class Visage {
  constructor(vrm) {
    this.vrm = vrm;
    const maillages = [];
    vrm.scene.traverse((o) => { if (o.isMesh && o.morphTargetInfluences?.length) maillages.push(o); });
    this.nom = choisirVisage(vrm, maillages);
    this.table = VISAGES[this.nom];
    this.poids = new Map(Object.keys(this.table.humeurs).map((h) => [h, h === "neutre" ? 1 : 0]));
    this.sortie = new Map();
    this.parle = 0;                          // de 0 (la bouche suit l'expression) à 1 (elle parle)
    this.voyelles = Object.fromEntries(Object.values(VOYELLES).map((v) => [v, 0]));
    this.pistes = new Map();                 // nom -> [[influences, indice, poids], …], résolu une fois pour toutes
    const g = vrm.expressionManager, liens = (nom) => (g?.getExpression(nom)?.binds ?? []).filter((lien) => lien.primitives);
    if (this.table.presets) {
      if (g && !separerLaBouche(g, maillages)) this.table = { ...this.table, humeurs: { ...this.table.humeurs, content: this.table.humeurs.neutre } };
      return;
    }
    for (const nom in this.voyelles) this.pistes.set(nom, liens(nom).flatMap(({ primitives, index, weight }) => primitives.map((m) => [m.morphTargetInfluences, index, weight])));
    const melanges = [this.table.clin, ...Object.values(this.table.humeurs).flatMap((h) => [h.sourcils, h.yeux, h.bouche])];
    for (const nom of new Set(melanges.flatMap((m) => Object.keys(m)))) {
      this.pistes.set(nom, maillages.flatMap((m) => {
        const i = /^\d+$/.test(nom) ? Number(nom) : m.morphTargetDictionary?.[nom];
        return i !== undefined && i < m.morphTargetInfluences.length ? [[m.morphTargetInfluences, i]] : [];
      }));
    }
  }

  ajouter(melange, k) {
    if (k > 0.001) for (const nom in melange) this.sortie.set(nom, (this.sortie.get(nom) ?? 0) + melange[nom] * k);
  }

  /** clin : de 0 (yeux ouverts) à 1 (fermés). parole : null, ou { voyelle } pendant qu'elle parle, ou { poids } pour chaque voyelle d'une danse. */
  avancer(dt, humeur, clin, parole = null) {
    this.parle += ((parole ? 1 : 0) - this.parle) * (1 - Math.exp(-dt * 14));
    for (const v in this.voyelles) this.voyelles[v] += ((parole?.poids ? parole.poids[v] * OUVERTURE : v === VOYELLES[parole?.voyelle] ? OUVERTURE : 0) - this.voyelles[v]) * (1 - Math.exp(-dt * 25));
    let somme = 0;
    for (const [h, p] of this.poids) {
      const n = p + ((h === humeur ? 1 : 0) - p) * (1 - Math.exp(-dt * 7));
      this.poids.set(h, n);
      somme += n;
    }
    this.sortie.clear();
    let ferme = 0;
    for (const [h, p] of this.poids) {
      const e = this.table.humeurs[h], k = p / somme;
      ferme += (e.ferme ?? 0) * k;
      this.ajouter(e.sourcils, k);
      this.ajouter(e.yeux, k * (1 - 0.8 * clin * (1 - (e.ferme ?? 0))));
      this.ajouter(e.bouche, k * (1 - this.parle));
    }
    this.ajouter(this.voyelles, 1);
    this.ajouter(this.table.clin, clin * (1 - ferme));
    const borne = (nom) => MathUtils.clamp(this.sortie.get(nom) ?? 0, 0, 1);
    const g = this.vrm.expressionManager;
    if (!this.table.presets) {
      // Une même déformation peut servir à une expression et à une voyelle : on remet tout à zéro, puis on ajoute
      for (const pistes of this.pistes.values()) for (const [influences, i] of pistes) influences[i] = 0;
      for (const [nom, pistes] of this.pistes) for (const [influences, i, poids = 1] of pistes) influences[i] = Math.min(1, influences[i] + borne(nom) * poids);
    } else if (g) {
      for (const e of g.expressions) e.weight = 0;
      for (const nom of this.sortie.keys()) g.setValue(nom, borne(nom));
      g.update();
    }
  }
}
