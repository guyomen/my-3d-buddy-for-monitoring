// La bulle du personnage flottant : la phrase du PC, ou ce qui passe avant elle.
import { degres, insecable, pourcent } from "./format.js";

const PRIORITES = ["annonce", "excuse", "calin"];                // ce qu'elle dit d'autre, le plus important d'abord
const $ = (id) => document.getElementById(id);

export function creerBulle() {
  const dits = {};                                               // pour chaque priorité, un texte et jusqu'à quand le montrer
  let finPhrase = 0;
  return {
    /** La souris est sur elle : la bulle reste, avec les mesures. */
    survol: false,
    /** De combien le haut de sa fenêtre dépasse de l'écran, en pixels. */
    plafond: 0,

    /** Montre la phrase du PC pendant un moment. Les durées sont en millisecondes. */
    bavarder(duree) { finPhrase = performance.now() + duree; },
    /** reponses : proposer de répondre, à un message du téléphone. */
    dire(priorite, texte, duree, reponses = false) { dits[priorite] = { texte, reponses, fin: performance.now() + duree }; },
    taire(...priorites) { for (const p of priorites) delete dits[p]; },

    /** erreur : passe avant tout le reste. */
    afficher(etat, phrase, erreur) {
      const maintenant = performance.now();
      for (const p of PRIORITES) if (maintenant > dits[p]?.fin) delete dits[p];
      const { texte: dit, reponses } = dits[PRIORITES.find((p) => dits[p])] ?? {};
      $("bulle").hidden = !(erreur || dit || (etat && (this.survol || maintenant < finPhrase)));
      $("phrase").textContent = insecable(erreur ?? dit ?? phrase ?? "");
      $("gourmands").hidden = Boolean(erreur ?? dit) || !etat?.gourmands;
      $("gourmands").textContent = insecable(`Surtout : ${etat?.gourmands}.`);
      $("reponses").hidden = Boolean(erreur) || !reponses;
      $("resume").hidden = !this.survol || !etat?.releve || !$("reponses").hidden;      // sinon, la bulle serait trop haute
      if (etat?.releve) {
        const { cpu_temperature: cpu, gpu_temperature: gpu, ram } = etat.mesures;
        $("resume").textContent = `CPU ${degres(cpu)} · GPU ${degres(gpu)} · RAM ${pourcent(ram)}`;
      }
      // Perchée tout en haut de l'écran, le haut de sa fenêtre dépasse : la bulle descend, quitte à cacher un peu ses cheveux
      $("bulle").style.translate = `0 ${Math.max(0, this.plafond + 4 - $("bulle").offsetTop)}px`;
    },
  };
}
