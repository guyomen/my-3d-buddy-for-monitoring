// Le visage d'un modèle VRM. Adapté de my-3d-friend-for-school, du même auteur.
//
// Chaque expression mélange des déformations (par nom, ou par numéro quand le fichier n'expose pas les noms) en trois groupes :
// sourcils, yeux (effacés pendant un clignement) et bouche. `ferme` : à quel point les yeux sont déjà fermés.
import { MathUtils } from "three";

const VROID = { clin: { Fcl_EYE_Close: 1 } };

const VISAGES = {
  // « happy » tire la langue et « blink » est vide dans ce fichier : tout est recomposé ici.
  sansNoms: {
    clin: { 27: 1, 28: 1 },
    humeurs: {
      neutre: { sourcils: { 19: 0.4 }, yeux: { 42: 0.2 }, bouche: { 14: 0.7 } },
      content: { sourcils: { 19: 1 }, yeux: { 42: 0.7 }, bouche: { 14: 1, 0: 0.3 } },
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
      content: { sourcils: { Fcl_BRW_Joy: 0.7 }, yeux: { Fcl_EYE_Joy: 0.6 }, bouche: { Fcl_MTH_Fun: 0.6, Fcl_MTH_Joy: 0.45 } },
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
      neutre: { sourcils: { Fcl_BRW_Joy: 0.5 }, yeux: {}, bouche: { Fcl_MTH_Fun: 0.8, Fcl_MTH_Joy: 0.2 } },
      content: { sourcils: { Fcl_BRW_Joy: 0.8 }, yeux: { Fcl_EYE_Fun: 0.8 }, bouche: { Fcl_MTH_Fun: 0.6, Fcl_MTH_Joy: 0.6 } },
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
      content: { sourcils: { '困る': 0.25 }, yeux: {}, bouche: { 'ワ': 0.4 } },
      joie: { sourcils: {}, yeux: { '笑い': 1 }, bouche: { 'ワ': 1 }, ferme: 1 },
      reflexion: { sourcils: { '困る': 0.6 }, yeux: {}, bouche: { 'う': 0.3 } },
      surprise: { sourcils: {}, yeux: {}, bouche: { 'お': 0.8 } },
      triste: { sourcils: { '困る': 1 }, yeux: { 'まばたき': 0.15 }, bouche: { '∧': 0.7 } },
      fache: { sourcils: { '怒り': 1 }, yeux: {}, bouche: { '∧': 0.8 } },
    },
  },
  // Modèle inconnu : expressions standard du VRM, à intensité prudente. Pas de « relaxed » : selon
  // les modèles il ferme les yeux ou fait apparaître un accessoire.
  standard: {
    presets: true,
    clin: { blink: 1 },
    humeurs: {
      neutre: { sourcils: {}, yeux: {}, bouche: {} },
      content: { sourcils: {}, yeux: {}, bouche: { happy: 0.3 } },
      joie: { sourcils: {}, yeux: { happy: 0.9 }, bouche: {}, ferme: 0.9 },
      reflexion: { sourcils: { sad: 0.15 }, yeux: {}, bouche: { ou: 0.15 } },
      surprise: { sourcils: { surprised: 0.7 }, yeux: {}, bouche: { oh: 0.2 } },
      triste: { sourcils: { sad: 0.6 }, yeux: {}, bouche: {} },
      fache: { sourcils: { angry: 0.8 }, yeux: {}, bouche: {} },
    },
  },
};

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
    this.pistes = new Map();                 // nom -> [[influences, indice], …], résolu une fois pour toutes
    if (this.table.presets) return;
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

  /** clin : de 0 (yeux ouverts) à 1 (fermés). */
  avancer(dt, humeur, clin) {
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
      this.ajouter(e.bouche, k);
    }
    this.ajouter(this.table.clin, clin * (1 - ferme));
    const borne = (nom) => MathUtils.clamp(this.sortie.get(nom) ?? 0, 0, 1);
    const g = this.vrm.expressionManager;
    if (!this.table.presets) {
      for (const [nom, pistes] of this.pistes) for (const [influences, i] of pistes) influences[i] = borne(nom);
    } else if (g) {
      for (const e of g.expressions) e.weight = 0;
      for (const nom of this.sortie.keys()) g.setValue(nom, borne(nom));
      g.update();
    }
  }
}
