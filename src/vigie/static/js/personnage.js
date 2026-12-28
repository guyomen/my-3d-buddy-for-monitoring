// Le personnage choisi, animé : un dessin en 2D, ou un modèle 3D ajouté par l'utilisateur. Le reste de la page ne connaît que
// changer({ personnage, humeur, nom, cause, energie, chaleur, lueur, ecart }), voir humeurs.js.
import { CHALEUR, ETEINT, H, L } from "./dessin.js";
import * as aurelie from "./personnages/aurelie.js";
import * as gabie from "./personnages/gabie.js";
import * as miku from "./personnages/miku.js";
import { lireModele } from "./source.js";

// Chacun offre NOM, TETE (le cadre de son icône) et dessiner(etat, t), qui rend 64×64 couleurs « #rrggbb » ou null.
// Les mêmes clés que dans bureau/src/fenetres.rs, qui en fait un menu.
const PERSONNAGES = { gabie, aurelie, miku }, IMAGES_PAR_SECONDE = 10;
const MODELE = "modele:";                 // « modele:Nom » : un fichier Nom.vrm
const INCONNU = { humeur: "deconnecte", nom: "", cause: "place", energie: 0 };      // avant le premier relevé

function creerDessin(toile, etat) {
  toile.width = L;
  toile.height = H;
  const ctx = toile.getContext("2d"), fixe = matchMedia("(prefers-reduced-motion: reduce)");
  const choisi = () => PERSONNAGES[etat.personnage] ?? gabie;

  function peindre(t) {
    ctx.clearRect(0, 0, L, H);
    choisi().dessiner(etat, t).forEach((c, i) => { if (c) { ctx.fillStyle = c; ctx.fillRect(i % L, Math.floor(i / L), 1, 1); } });
  }
  function icone() {           // sa tête dans l'onglet du navigateur
    const petite = document.createElement("canvas"), [x, y, cote] = choisi().TETE;
    petite.width = petite.height = 32;
    const dessin = petite.getContext("2d");
    dessin.imageSmoothingEnabled = false;
    dessin.drawImage(toile, x, y, cote, cote, 0, 0, 32, 32);
    const lien = document.querySelector("link[rel=icon]");
    if (lien) lien.href = petite.toDataURL();
  }
  peindre(1);
  setInterval(() => { if (!fixe.matches && !document.hidden && !toile.hidden) peindre(performance.now() / 1000); }, 1000 / IMAGES_PAR_SECONDE);

  return {
    changer(nouvel) {
      const autre = ["personnage", "humeur", "cause", "chaleur"].some((cle) => nouvel[cle] !== etat[cle]);
      etat = nouvel;
      if (!autre) return;
      peindre(fixe.matches ? 1 : performance.now() / 1000);
      toile.setAttribute("aria-label", `${choisi().NOM}, ${nouvel.nom}`);
      icone();
    },
  };
}

export function creerPersonnage(toile, etat = INCONNU) {
  const dessin = creerDessin(toile, etat);
  let modele = null, voulu = null, erreur = null, geste = { geste: null, sens: 1, assise: false };

  async function charger(cle) {
    const nom = cle.slice(MODELE.length), toile3d = document.createElement("canvas");
    toile3d.className = "modele";
    toile3d.setAttribute("role", "img");
    let pret = null;
    try {
      const [{ creerModele }, octets] = await Promise.all([import("./modele/scene.js"), lireModele(nom)]);      // three.js : seulement s'il sert
      if (voulu !== cle) return;
      toile.after(toile3d);
      pret = await creerModele(toile3d, octets);
      if (voulu !== cle) throw new Error("un autre personnage a été choisi entre-temps");
      modele = { ...pret, nom, toile: toile3d };
      habiller();
      modele.conduire(geste.geste, geste.sens);
    } catch (e) {
      pret?.liberer();
      toile3d.remove();
      if (voulu !== cle) return;
      console.error(e);
      erreur = `${nom} ne s'affiche pas : ${e.message ?? e}`;
      toile.hidden = false;
    }
  }
  // La chaleur du PC : une lueur autour du modèle, qui garde ses propres couleurs. Elle s'éteint par le menu
  function habiller() {
    const absent = etat.humeur === "deconnecte", teinte = absent ? ETEINT : CHALEUR[etat.chaleur ?? 0];
    modele.changer({ ...etat, assise: geste.assise });
    modele.toile.style.filter = `${absent ? "grayscale(0.8) " : ""}${etat.lueur ? `drop-shadow(0 0 1px ${teinte}) drop-shadow(0 0 5px ${teinte})` : ""}`;
    modele.toile.setAttribute("aria-label", `${modele.nom}, ${etat.nom}`);
  }

  return {
    changer(nouvel) {
      etat = nouvel;
      const cle = nouvel.personnage?.startsWith(MODELE) ? nouvel.personnage : null;
      if (cle !== voulu) {
        voulu = cle;
        erreur = null;
        modele?.liberer();
        modele?.toile.remove();
        modele = null;
        toile.hidden = Boolean(cle);
        if (cle) charger(cle);
      }
      dessin.changer(nouvel);
      if (modele) habiller();
    },
    /** La toile visible, avec une image dedans : celle d'un modèle 3D se vide après l'affichage. */
    image() { modele?.dessiner(); return modele?.toile ?? toile; },
    get erreur() { return erreur; },
    /** La souris a bougé, ou on déplace le personnage : seuls les modèles 3D réagissent. */
    regarder(x, y) { modele?.regarder(x, y); },
    porter() { modele?.porter(); },
    /** Ce que la promenade lui fait faire : { geste, sens, assise }, voir bureau/src/promenade.rs. */
    conduire(nouveau) {
      geste = nouveau;
      if (modele) { habiller(); modele.conduire(geste.geste, geste.sens); }
    },
    /** Où sont ses pieds, son siège, ses mains levées et sa tête, en parts de la hauteur de l'image ; null pour un dessin. */
    reperes() { return modele?.reperes() ?? null; },
  };
}
