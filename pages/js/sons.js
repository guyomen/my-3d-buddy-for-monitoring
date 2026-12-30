// Les sons du personnage : une clochette pour un minuteur, des notes pour un problème, et une voix qui babille comme dans un
// jeu vidéo. Tout est calculé : aucun fichier, sauf la musique que chacun ajoute à ses danses. reglages : { signaux, voix, volume }, la section [sons] de config.toml.
const PRUDENCE = 0.8;                                           // à fond, elle ne doit faire sursauter personne

/** Au carré : c'est ainsi que l'oreille entend « deux fois moins fort ». */
const force = (volume) => PRUDENCE * (volume / 100) ** 2;

/** Une sortie qui se ferme toute seule : un son laissé ouvert empêcherait le PC de se mettre en veille. */
function ouvrir(volume) {
  const ctx = new AudioContext(), sortie = ctx.createGain();
  sortie.gain.value = force(volume);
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

/** Quand chaque syllabe se dit, en secondes ; voyelle : celle qu'on entend. */
export function paroles(texte) {
  const dites = [];
  let duree = 0;
  for (const son of syllabes(texte)) {
    if (son !== ",") dites.push({ son, voyelle: son.match(/[aeiouy]/)[0], debut: duree });
    duree += son === "," ? SILENCE : SYLLABE;
  }
  return { dites, duree };
}

/** Ce que fait la bouche, t secondes après le début : null si elle ne parle pas, sinon { voyelle }, null entre deux syllabes. */
export function boucheA({ dites, duree }, t) {
  if (!dites.length || t < 0 || t >= duree) return null;
  return { voyelle: dites.find(({ debut }) => t >= debut && t < debut + SYLLABE * 0.65)?.voyelle ?? null };
}

let enCours = null;                                             // une seule phrase à la fois

/** Fait babiller le texte ; retard, en secondes. Rend une fonction qui dit à tout moment ce que fait la bouche, même voix coupée. */
export function parler(texte, personnage, reglages, retard = 0) {
  enCours?.fermer(0);
  enCours = null;
  const phrase = paroles(texte), { dites, duree } = phrase;
  if (!reglages?.voix || !reglages.volume || !dites.length) {
    const debut = performance.now() / 1000 + retard;
    return () => boucheA(phrase, performance.now() / 1000 - debut);
  }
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
  for (const [i, { son, voyelle, debut }] of dites.entries()) {
    const t = depart + debut, monte = question && i > dites.length - 4 ? 1.12 + 0.08 * (i - dites.length + 3) : 1;
    const hauteur = base * monte * (0.9 + Math.random() * 0.22);
    gorge.frequency.setValueAtTime(hauteur * 1.06, t);
    gorge.frequency.linearRampToValueAtTime(hauteur, t + SYLLABE);
    bouche.forEach((filtre, n) => filtre.frequency.setValueAtTime(FORMANTS[voyelle][n], t));
    souffle.gain.setValueAtTime(0, t);
    souffle.gain.linearRampToValueAtTime(0.5, t + 0.014);
    souffle.gain.setValueAtTime(0.5, t + SYLLABE * 0.55);
    souffle.gain.linearRampToValueAtTime(0, t + SYLLABE * 0.95);
    if (/^[cfkpqstxz]/.test(son)) {                               // une consonne sourde : un petit souffle
      const source = ctx.createBufferSource(), gain = ctx.createGain();
      source.buffer = bruit;
      gain.gain.value = 0.12;
      source.connect(gain).connect(sortie);
      source.start(Math.max(0, t - 0.012));
    }
  }
  gorge.start(depart);
  gorge.stop(depart + duree);
  voix.fermer(depart + duree - ctx.currentTime + 0.3);
  // L'horloge du son, et non celle de la page : il peut mettre un moment à démarrer
  return () => (ctx.state === "closed" ? null : boucheA(phrase, ctx.currentTime - (ctx.outputLatency || 0) - depart));
}

// ---------------------------------------------------------------- la musique d'une danse
/** Prête à jouer, ou null s'il n'y en a pas ou si le volume est à zéro. octets : un fichier audio. */
export async function preparerMusique(octets, reglages) {
  if (!octets.byteLength || !reglages?.volume) return null;
  const { ctx, sortie, fermer } = ouvrir(reglages.volume), fondu = ctx.createGain();
  fondu.connect(sortie);
  let piste, source = null, debut = 0;
  try { piste = await ctx.decodeAudioData(octets); } catch (e) { fermer(0); throw e; }

  /** calage : de combien elle part après la danse, en secondes ; avant, si c'est négatif. */
  function caler(calage) {
    source?.stop();
    const ici = Math.max(ctx.currentTime + 0.05, debut), place = ici - debut - calage;
    if (place >= piste.duration) { source = null; return; }
    source = ctx.createBufferSource();
    source.buffer = piste;
    source.connect(fondu);
    if (place < 0) source.start(ici - place); else source.start(ici, place);
  }

  return {
    caler,
    /** Dans tant de secondes ; duree : celle de la danse, la musique s'éteint avec elle. */
    lancer(retard, calage, duree) {
      debut = ctx.currentTime + retard;
      fondu.gain.setValueAtTime(1, debut + Math.max(0, duree - 0.5));
      fondu.gain.linearRampToValueAtTime(0, debut + duree + 1);
      caler(calage);
    },
    /** Où en est la danse, à l'oreille ; null si le son ne tourne pas. */
    heure: () => (ctx.state === "running" ? ctx.currentTime - (ctx.outputLatency || 0) - debut : null),
    regler(volume) { sortie.gain.setTargetAtTime(force(volume), ctx.currentTime, 0.1); },
    arreter() {
      fondu.gain.cancelScheduledValues(ctx.currentTime);
      fondu.gain.setTargetAtTime(0, ctx.currentTime, 0.12);
      fermer(0.7);
    },
  };
}
