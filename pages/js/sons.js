// Les sons du personnage : une clochette pour un minuteur, des notes pour un problème, et une voix qui babille comme dans un
// jeu vidéo. Tout est calculé : aucun fichier. reglages : { signaux, voix, volume }, la section [sons] de config.toml.
const PRUDENCE = 0.8;                                           // à fond, elle ne doit faire sursauter personne

/** Une sortie qui se ferme toute seule : un son laissé ouvert empêcherait le PC de se mettre en veille. */
function ouvrir(volume) {
  const ctx = new AudioContext(), sortie = ctx.createGain();
  sortie.gain.value = PRUDENCE * (volume / 100) ** 2;           // au carré : c'est ainsi que l'oreille entend « deux fois moins fort »
  sortie.connect(ctx.destination);
  return { ctx, sortie, fermer(dans) { setTimeout(() => { if (ctx.state !== "closed") ctx.close(); }, dans * 1000); } };
}

// ---------------------------------------------------------------- les signaux
// [hauteur, départ, durée] de chaque note, en hertz et en secondes ; suite : quand la voix peut commencer
const DRING = [[1047, 0], [1319, 0.11], [1568, 0.22]].map(([f, t]) => [f, t, 0.8]);
const SIGNAUX = {
  minuteur: { onde: "sine", tinte: 0.3, suite: 1.5, notes: [...DRING, ...DRING.map(([f, t, d]) => [f, t + 0.7, d])] },
  attention: { onde: "triangle", tinte: 0, suite: 0.7, notes: [[880, 0, 0.4], [659, 0.18, 0.5]] },
  alerte: { onde: "triangle", tinte: 0.15, suite: 1.4, notes: [[440, 0, 0.3], [330, 0.2, 0.45], [440, 0.65, 0.3], [330, 0.85, 0.6]] },
};

function note(ctx, sortie, onde, force, [hauteur, depart, duree]) {
  const source = ctx.createOscillator(), gain = ctx.createGain(), t = ctx.currentTime + 0.05 + depart;
  source.type = onde;
  source.frequency.value = hauteur;
  gain.gain.setValueAtTime(0, t);
  gain.gain.linearRampToValueAtTime(force, t + 0.008);
  gain.gain.exponentialRampToValueAtTime(0.001, t + duree);
  source.connect(gain).connect(sortie);
  source.start(t);
  source.stop(t + duree);
}

/** Rend dans combien de secondes la voix peut commencer : 0 si les signaux sont coupés. */
export function signaler(nom, reglages) {
  if (!reglages?.signaux || !reglages.volume) return 0;
  const { onde, tinte, suite, notes } = SIGNAUX[nom], { ctx, sortie, fermer } = ouvrir(reglages.volume);
  for (const [f, t, d] of notes) {
    note(ctx, sortie, onde, 0.5, [f, t, d]);
    if (tinte) note(ctx, sortie, "sine", 0.5 * tinte, [f * 2.76, t, d / 3]);      // l'harmonique d'une cloche
  }
  fermer(Math.max(...notes.map(([, t, d]) => t + d)) + 0.3);
  return suite;
}

// ---------------------------------------------------------------- la voix
const VOIX = { gabie: 330, aurelie: 270, miku: 420 };           // en hertz ; un modèle 3D tire la sienne de son nom
const FORMANTS = { a: [850, 1500], e: [480, 1900], i: [330, 2700], o: [500, 1000], u: [350, 2100], y: [330, 2600] };
const SYLLABE = 0.095, SILENCE = 0.13, SYLLABES_MAX = 36;       // secondes ; au-delà, le babillage lasse

function hauteurDe(personnage) {
  if (VOIX[personnage]) return VOIX[personnage];
  let n = 0;
  for (const c of personnage) n = (n * 31 + c.codePointAt(0)) % 9973;
  return 250 + n % 170;
}

/** Les syllabes d'un texte, « , » pour une pause. Un chiffre en fait une ; les symboles se taisent. */
export function syllabes(texte) {
  const simple = texte.normalize("NFD").replace(/\p{M}/gu, "").replace(/œ/gi, "e").toLowerCase();
  const morceaux = simple.match(/[b-df-hj-np-tv-xz]*[aeiouy]+|\d|[,.!?…:;]+/g) ?? [];
  return morceaux.slice(0, SYLLABES_MAX).map((m) => (/^\d$/.test(m) ? "te" : /[a-z]/.test(m) ? m : ","));
}

let enCours = null;                                             // une seule phrase à la fois

/** Fait babiller le texte ; retard, en secondes. */
export function parler(texte, personnage, reglages, retard = 0) {
  enCours?.fermer(0);
  enCours = null;
  const suite = syllabes(texte);
  if (!reglages?.voix || !reglages.volume || !suite.some((s) => s !== ",")) return;
  const voix = enCours = ouvrir(reglages.volume), { ctx, sortie } = voix, base = hauteurDe(personnage);
  const gorge = ctx.createOscillator(), souffle = ctx.createGain(), depart = ctx.currentTime + 0.05 + retard;
  gorge.type = "sawtooth";
  souffle.gain.value = 0;
  // La bouche : deux résonances, qui font la voyelle
  const bouche = [1, 0.6].map((force) => {
    const filtre = ctx.createBiquadFilter(), gain = ctx.createGain();
    filtre.type = "bandpass";
    filtre.Q.value = 5;
    gain.gain.value = force * 3;
    gorge.connect(filtre).connect(gain).connect(souffle);
    return filtre;
  });
  souffle.connect(sortie);
  const bruit = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * 0.03), ctx.sampleRate);
  bruit.getChannelData(0).forEach((_, i, d) => { d[i] = (Math.random() * 2 - 1) * (1 - i / d.length); });

  const question = /\?[^\p{L}]*$/u.test(texte);
  let t = depart;
  for (const [i, s] of suite.entries()) {
    if (s === ",") { t += SILENCE; continue; }
    const monte = question && i > suite.length - 5 ? 1.12 + 0.08 * (i - suite.length + 4) : 1;
    const hauteur = base * monte * (0.9 + Math.random() * 0.22), voyelle = s.match(/[aeiouy]/)[0];
    gorge.frequency.setValueAtTime(hauteur * 1.06, t);
    gorge.frequency.linearRampToValueAtTime(hauteur, t + SYLLABE);
    bouche.forEach((filtre, n) => filtre.frequency.setValueAtTime(FORMANTS[voyelle][n], t));
    souffle.gain.setValueAtTime(0, t);
    souffle.gain.linearRampToValueAtTime(0.5, t + 0.014);
    souffle.gain.setValueAtTime(0.5, t + SYLLABE * 0.55);
    souffle.gain.linearRampToValueAtTime(0, t + SYLLABE * 0.95);
    if (/^[cfkpqstxz]/.test(s)) {                               // une consonne sourde : un petit souffle
      const source = ctx.createBufferSource(), gain = ctx.createGain();
      source.buffer = bruit;
      gain.gain.value = 0.12;
      source.connect(gain).connect(sortie);
      source.start(Math.max(0, t - 0.012));
    }
    t += SYLLABE;
  }
  gorge.start(depart);
  gorge.stop(t);
  voix.fermer(t - ctx.currentTime + 0.3);
}
