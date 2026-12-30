// Joue une danse et sa musique ensemble. C'est le son qui donne l'heure : une image en retard ne décale rien.
import { preparerMusique } from "./sons.js";
import { lireDanse, lireMusique } from "./source.js";

const DEPART = 0.15, FONDU = 1.2;                              // secondes

/** Une horloge qui avance par à-coups, comme celle du son, rendue régulière : celle de la page, recalée peu à peu. */
export function lisser(horloge, page = () => performance.now() / 1000) {
  let ecart = null;
  return () => {
    const ici = page(), heure = horloge();
    if (heure !== null) ecart = ecart === null || Math.abs(heure - ici - ecart) > 0.2 ? heure - ici : ecart + (heure - ici - ecart) * 0.05;
    return ecart === null ? null : ici + ecart;
  };
}

/** finie(numero) : à la fin, ou si elle ne peut pas se jouer ; dire(texte) : ce qui n'a pas marché. */
export function creerDanse(personnage, finie, dire) {
  let numero = null, enCours = null;                           // la danse demandée, et celle qu'on joue : { musique, horloge, duree }

  function arreter() {
    if (!enCours) return;
    enCours.musique?.arreter();
    personnage.danser(null);
    enCours = null;
  }

  async function commencer(danse, sons) {
    const cette = () => numero === danse.numero;
    let musique = null;
    try {
      const [{ lireVmd }, octets, son] = await Promise.all([import("./modele/danses.js"), lireDanse(danse.nom), lireMusique(danse.nom)]);      // three.js : seulement s'il sert
      const vmd = lireVmd(octets);
      musique = await preparerMusique(son, sons).catch(() => { dire(`Je danse sans musique : je n'arrive pas à lire celle de « ${danse.nom} ».`); return null; });
      if (!cette()) return musique?.arreter();
      const debut = performance.now() / 1000 + DEPART, page = () => performance.now() / 1000 - debut;
      musique?.lancer(DEPART, danse.calage, vmd.duree);
      const horloge = musique ? lisser(musique.heure) : page;
      if (!personnage.danser(vmd, horloge)) throw new Error("ce personnage ne peut pas danser maintenant");
      // Le son peut ne jamais démarrer : la danse finit quand même
      enCours = { musique, calage: danse.calage, terminee: () => (horloge() ?? page()) > vmd.duree + FONDU };
    } catch (e) {
      musique?.arreter();
      if (!cette()) return;
      console.error(e);
      dire(`Je n'arrive pas à danser « ${danse.nom} » : ${e.message ?? e}`);
      finie(danse.numero);
    }
  }

  return {
    /** danse : { numero, nom, calage } ou null, telle que la vigie la donne chaque seconde. */
    suivre(danse, sons) {
      if ((danse?.numero ?? null) !== numero) {
        arreter();
        numero = danse?.numero ?? null;
        if (danse) commencer(danse, sons);
      } else if (enCours) {
        enCours.musique?.regler(sons.volume);
        if (danse.calage !== enCours.calage) enCours.musique?.caler(enCours.calage = danse.calage);
        if (enCours.terminee()) { arreter(); finie(numero); }
      }
    },
  };
}
