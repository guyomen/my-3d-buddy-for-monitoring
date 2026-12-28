// Les états et les mesures du serveur, tels qu'on les montre. Partagé par la page et par le personnage flottant.
import { degres, pourcent } from "./format.js";

export const ETATS = {   // nom affiché, signe, niveau de couleur (null : gris)
  repos: ["Au repos", "z", 0], tranquille: ["Tranquille", "✓", 0], occupe: ["Au travail", "♪", 0],
  attention: ["Attention", "!", 1], alerte: ["Alerte", "!", 2], deconnecte: ["Capteurs introuvables", "?", null],
};
export const NOMS = {
  cpu_temperature: ["Température du processeur", degres], cpu_charge: ["Charge du processeur", pourcent],
  gpu_temperature: ["Température de la carte graphique", degres], gpu_point_chaud: ["Point chaud de la carte graphique", degres],
  gpu_charge: ["Charge de la carte graphique", pourcent], gpu_memoire: ["Mémoire de la carte graphique", pourcent],
  ram: ["RAM", pourcent], memoire_virtuelle: ["Mémoire virtuelle", pourcent],
  disque_temperature: ["Température du disque", degres], disque_espace: ["Espace disque occupé", pourcent],
};
export const valeurDe = (probleme, mesures) => NOMS[probleme.mesure][1](mesures[probleme.mesure]);

// Ce que le personnage doit jouer (voir personnage.js)
export function humeurDe({ etat, problemes, mesures, chaleur: palier, personnage, pieds = 0, lueur = true }) {
  const principal = problemes[0]?.mesure ?? "", chaud = principal.includes("temperature") || principal.includes("chaud");
  const degres = Math.max(mesures.cpu_temperature ?? 0, mesures.gpu_temperature ?? 0);
  return {
    personnage, lueur, ecart: pieds / 100, humeur: etat, nom: ETATS[etat][0], cause: chaud ? "chaleur" : "place",
    energie: Math.max(mesures.cpu_charge ?? 0, mesures.gpu_charge ?? 0) / 100,
    // De 0 (bleu) à 4 (mauve). La version web ne calcule pas le palier : les seuils d'origine suffisent
    chaleur: chaud ? 4 : palier ?? [50, 60, 70].filter((seuil) => degres >= seuil).length,
  };
}
