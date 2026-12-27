// Mise en forme française des valeurs ; null (capteur absent) s'écrit « — ».
const nombre = (decimales) => new Intl.NumberFormat("fr-FR", { minimumFractionDigits: decimales, maximumFractionDigits: decimales });
const ENTIER = nombre(0), DIXIEME = nombre(1);
const ecrire = (format, unite) => (v) => (v == null ? "—" : `${format.format(v)}\u00a0${unite}`);

export const degres = ecrire(ENTIER, "°C");
export const pourcent = ecrire(ENTIER, "%");
export const watts = ecrire(ENTIER, "W");
export const tours = ecrire(ENTIER, "tr/min");
export const ghz = (mhz) => ecrire(DIXIEME, "GHz")(mhz == null ? null : mhz / 1000);
export const go = (v) => ecrire(v >= 100 ? ENTIER : DIXIEME, "Go")(v);
export const goSur = (utilise, total) => (utilise == null || total == null ? "—" : `${go(utilise).replace("\u00a0Go", "")} / ${go(total)}`);
export const debit = (octets) => (octets == null ? "—"
  : octets >= 1024 ** 2 ? ecrire(DIXIEME, "Mo/s")(octets / 1024 ** 2) : ecrire(ENTIER, "Ko/s")(octets / 1024));
// Pas de « ! » ni d'unité seuls en début de ligne
export const insecable = (texte) => texte.replace(/ ([!?:;%°♪]|Go\b)/g, "\u00a0$1");
export const heure = (t) => new Date(t * 1000).toLocaleTimeString("fr-FR");
