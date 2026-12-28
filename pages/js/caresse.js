// Reconnaît une caresse : des allers-retours de la souris sur le personnage, dans n'importe quel sens. Rien de la page ici : le
// temps est un paramètre.
const AMPLITUDE = 8;                         // pixels avant qu'un retour compte : peu, car un petit personnage est vite traversé
const DEMI_TOURS = 2, FENETRE = 2000, REPIT = 3000;                 // les durées sont en millisecondes

/** Les demi-tours sur un axe : rend une fonction (position, t) → combien dans les derniers instants. */
function compter() {
  let sens = 0, bout = null, vu = 0, demiTours = [];                // bout : le plus loin atteint dans ce sens
  return (p, t) => {
    if (bout === null || t - vu > FENETRE) { sens = 0; bout = p; demiTours = []; }
    vu = t;
    if ((p - bout) * sens > 0) bout = p;
    else if (Math.abs(p - bout) >= AMPLITUDE) {
      if (sens) demiTours.push(t);
      sens = Math.sign(p - bout);
      bout = p;
    }
    demiTours = demiTours.filter((d) => t - d < FENETRE);
    return demiTours.length;
  };
}

/** Rend une fonction (x, y, t) → true quand la caresse est reconnue, puis à nouveau tous les REPIT tant qu'elle dure. */
export function creerCaresse() {
  const enX = compter(), enY = compter();
  let finRepit = 0;
  return (x, y, t) => {
    if (Math.max(enX(x, t), enY(y, t)) < DEMI_TOURS || t < finRepit) return false;
    finRepit = t + REPIT;
    return true;
  };
}
