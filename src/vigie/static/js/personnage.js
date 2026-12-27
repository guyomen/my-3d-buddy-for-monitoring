// Le personnage choisi, animé. Le reste de la page ne connaît que changer({ personnage, humeur, nom, cause, energie, chaleur }) :
// un personnage 3D (VRM) pourra s'ajouter en offrant la même fonction.
import { H, L } from "./dessin.js";
import * as aurelie from "./personnages/aurelie.js";
import * as gabie from "./personnages/gabie.js";
import * as miku from "./personnages/miku.js";

// Chacun offre NOM, TETE (le cadre de son icône) et dessiner(etat, t), qui rend 64×64 couleurs « #rrggbb » ou null.
// Les mêmes clés que dans bureau/src/fenetres.rs, qui en fait un menu.
const PERSONNAGES = { gabie, aurelie, miku }, IMAGES_PAR_SECONDE = 10;
const INCONNU = { humeur: "deconnecte", nom: "", cause: "place", energie: 0 };      // avant le premier relevé

export function creerPersonnage(toile, etat = INCONNU) {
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
  setInterval(() => { if (!fixe.matches && !document.hidden) peindre(performance.now() / 1000); }, 1000 / IMAGES_PAR_SECONDE);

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
