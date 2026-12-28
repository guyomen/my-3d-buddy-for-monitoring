// Reconnaît une caresse : des allers-retours de la souris sur le personnage. Rien de la page ici : le temps est un paramètre.
const AMPLITUDE = 18;                        // pixels avant qu'un retour en arrière compte : un tremblement n'est pas une caresse
const DEMI_TOURS = 3, FENETRE = 1500, REPIT = 8000;                 // les durées sont en millisecondes

/** Rend une fonction (x, t) → true quand la caresse est reconnue, pas plus d'une fois par REPIT. */
export function creerCaresse() {
  let sens = 0, bout = null, vu = 0, demiTours = [], finRepit = 0;    // bout : le plus loin atteint dans ce sens
  return (x, t) => {
    if (bout === null || t - vu > FENETRE) { sens = 0; bout = x; demiTours = []; }
    vu = t;
    if ((x - bout) * sens > 0) bout = x;
    else if (Math.abs(x - bout) >= AMPLITUDE) {
      if (sens) demiTours.push(t);
      sens = Math.sign(x - bout);
      bout = x;
    }
    demiTours = demiTours.filter((d) => t - d < FENETRE);
    if (demiTours.length < DEMI_TOURS || t < finRepit) return false;
    demiTours = [];
    finRepit = t + REPIT;
    return true;
  };
}
