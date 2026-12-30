// Anime le corps d'un modèle VRM : enchaîne les mouvements de mouvements.js, et les fond l'un dans l'autre. Adapté de
// my-3d-friend-for-school, du même auteur.
//
// Les bras sont décrits par des cibles (« la main contre la joue ») et non par des angles, d'après les mesures du modèle : la même
// pose convient à tous. Repère : voir squelette.js. Pour un VRM 0.x, les rotations sont converties en les écrivant sur les os.
import * as THREE from "three";
import { VRMSpringBoneJoint } from "@pixiv/three-vrm";
import { ACTIONS, DE_MIKU, HUMEURS, POSES, pas } from "./mouvements.js";
import { Objets } from "./objets.js";
import { Danse } from "./danses.js";
import { MAINS, Ressort, TAU, flot, hasard, mesurer, poserDoigts, resoudreBras, v3 } from "./squelette.js";
import { RESSORTS_AJOUTES, Visage } from "./visage.js";

const Q4 = THREE.Quaternion, X = v3(1, 0, 0), Z = v3(0, 0, 1), PAS = 1 / 60;
const { clamp, smoothstep } = THREE.MathUtils;
const _q = new Q4(), _q2 = new Q4(), _e = new THREE.Euler();

const COTES = [["left", "g", 0], ["right", "d", 1]];
const OS_BUSTE = ["spine", "chest", "upperChest", "neck", "head", "leftShoulder", "rightShoulder"];
const auHasard = (liste) => liste[Math.floor(Math.random() * liste.length)];
const tourne = (a) => Math.atan2(Math.sin(a), Math.cos(a));    // le même angle, entre -π et π

const pied = () => ({ x: 0, z: 0, haut: 0, lacet: 0, angle: 0, dirige: 0 });       // dirige : 1 si le mouvement choisit lui-même l'angle du pied
// dos : son arrondi, le bas un peu creusé et le haut vers l'avant ; la tête reste droite
const immobile = () => ({ tete: v3(0, 0, 0), buste: v3(0, 0, 0), bassin: v3(0, 0, 0), dos: 0, epaules: [0, 0], pieds: [pied(), pied()], saut: 0, pli: 0, appui: 0, lacet: 0, tour: 0 });

/** Ajoute l'état r à s, avec le poids k. miroir : la droite et la gauche sont échangées. */
function ajouter(s, r, k, miroir) {
  const c = miroir ? -k : k, [a, b] = miroir ? [1, 0] : [0, 1];
  for (const n of ["tete", "buste", "bassin"]) { s[n].x += k * r[n].x; s[n].y += c * r[n].y; s[n].z += c * r[n].z; }
  for (const n of ["saut", "pli", "dos"]) s[n] += k * r[n];
  for (const n of ["appui", "lacet"]) s[n] += c * r[n];
  s.tour += miroir ? -r.tour : r.tour;                        // une pirouette va jusqu'au bout
  [a, b].forEach((de, vers) => { s.epaules[vers] += k * r.epaules[de]; for (const n in s.pieds[vers]) s.pieds[vers][n] += k * r.pieds[de][n]; });
}

export class Corps {
  constructor(vrm, nom = "") {
    this.vrm = vrm;
    this.miku = /miku|ミク/i.test([nom, vrm.meta?.name, vrm.meta?.title].join(" "));
    this.v0 = vrm.meta?.metaVersion === "0";
    this.mesures = mesurer(vrm);
    this.visage = new Visage(vrm);
    this.objets = new Objets(vrm, this.mesures);
    this.os = {};
    for (const nom of Object.keys(vrm.humanoid.humanBones)) this.os[nom] = vrm.humanoid.getNormalizedBoneNode(nom);
    this.hanchesRepos = this.os.hips.position.clone();
    this.face = vrm.scene.rotation.y;                         // l'angle où elle regarde la caméra
    this.t = hasard(0, 50);
    this.couches = [];                                        // mouvements en cours ; les précédents s'effacent en fondu
    this.humeur = null; this.portee = false; this.geste = null; this.sens = 1;
    this.angle = 0; this.marche = 0; this.pietine = new Ressort(0, 2, 1); this.attention = new Ressort(1, 1.2, 1);
    this.ecart = new Ressort(0, 1.5, 1);                      // des pieds, en plus de celui du modèle
    this.appui = new Ressort(0, 0.32, 1); this.appuiCible = 0; this.prochainAppui = 3;
    this.assise = new Ressort(0, 0.7, 1); this.surSiege = false; this.accoudee = false; this.jambes = 0; this.jupe = []; this.volants = [];
    this.cap = new Ressort(0, 1.8, 1); this.serre = new Ressort(0, 2, 1); this.conduite = new Ressort(0, 3, 1);
    this.fermeture = new Ressort(0, 0.9, 1);
    this.danse = null; this.pas = 0; this.horloge = null; this.coupee = false; this.enDanse = new Ressort(0, 1.1, 1);       // une danse .vmd, et où elle en est, en secondes
    this.bouche = null; this.parole = null;                   // bouche : voir parler(), dans sons.js ; parole : ce qu'elle en dit maintenant
    this.clin = { debut: -1, prochain: 1.5 };
    this.lacet = new Ressort(0, 1.3, 1); this.tangage = new Ressort(0, 1.3, 1);
    this.quats = {};
    for (const [c] of COTES) for (const s of ["UpperArm", "LowerArm", "Hand", "UpperLeg", "LowerLeg", "Foot"]) this.quats[c + s] = new Q4();
    for (const n of ["hips", ...OS_BUSTE]) this.quats[n] = new Q4();
    this.formes = {};
    for (const [c] of COTES) for (const f of Object.keys(MAINS)) this.formes[c + f] = poserDoigts(c, f, {});
    this.doigts = Object.fromEntries(COTES.map(([c]) => [c, Object.keys(this.formes[`${c}souple`]).filter((n) => this.os[n])]));
    for (const [c] of COTES) for (const n of this.doigts[c]) this.quats[n] = new Q4();
    this.ik = { haut: new Q4(), avant: new Q4(), main: new Q4() };
    this.reste = 0;
    this.reglerRessorts();
    // Ces modèles ne tournent les yeux que d'un neuvième de l'angle visé : l'amplitude maximale est atteinte dès 24°
    for (const n of ["HorizontalInner", "HorizontalOuter", "VerticalDown", "VerticalUp"]) {
      const r = vrm.lookAt?.applier?.[`rangeMap${n}`];
      if (r) r.inputMaxValue = Math.min(r.inputMaxValue, 24);
    }
  }

  /** Mèches et vêtements. */
  reglerRessorts() {
    const g = this.vrm.springBoneManager, h = this.vrm.humanoid, bras = new Set(), cheveux = new Set();
    if (!g) return;
    for (const [c] of COTES) for (const n of ["UpperArm", "LowerArm", "Hand"]) h.getRawBoneNode(c + n)?.traverse((o) => bras.add(o));
    h.getRawBoneNode("head")?.traverse((o) => cheveux.add(o));
    // Les bras ne repoussent pas les cheveux : sinon les couettes s'envolent quand elle lève la main
    for (const j of g.joints) {
      if (cheveux.has(j.bone)) j.colliderGroups = j.colliderGroups.filter((k) => !k.colliders.some((c) => bras.has(c) || bras.has(c.parent)));
    }
    // Le devant de la jupe : assise, il doit suivre les cuisses au lieu de pendre entre les jambes
    const hanches = h.getRawBoneNode("hips"), corps = new Set(Object.keys(h.humanBones).map((n) => h.getRawBoneNode(n))), m = this.mesures, p = v3(0, 0, 0);
    this.jupe = [...g.joints].filter((j) => {
      let o = j.bone.parent;
      while (o && !corps.has(o)) o = o.parent;
      j.bone.getWorldPosition(p);
      return o === hanches && p.z > m.cuisse.z && m.cuisse.y - p.y < 0.7 * m.J1;
    }).map((j) => ({ reglage: j.settings, force: j.settings.gravityPower, vers: j.settings.gravityDir.clone() }));
    // Toute la jupe : pendant une danse, on la freine, sinon elle se soulève à chaque saut
    const jambes = new Set([hanches, ...COTES.flatMap(([c]) => [h.getRawBoneNode(`${c}UpperLeg`), h.getRawBoneNode(`${c}LowerLeg`)])]);
    this.volants = [...g.joints].filter((j) => {
      let o = j.bone.parent;
      while (o && !corps.has(o)) o = o.parent;
      return jambes.has(o);
    }).map((j) => ({ reglage: j.settings, frein: j.settings.dragForce, force: j.settings.gravityPower }));
    const ajouts = RESSORTS_AJOUTES[this.visage.nom];
    if (!ajouts) return;
    this.vrm.scene.traverse((o) => {
      const r = ajouts.find(([motif]) => motif.test(o.name));
      if (r && o.isBone) g.addJoint(new VRMSpringBoneJoint(o, o.children[0] ?? null, { stiffness: r[1], dragForce: r[2], gravityPower: 0, hitRadius: 0 }));
    });
    g.setInitState();
  }

  /** Accoudée, elle ne garde d'un autre mouvement que le visage et la tête. */
  adapter(def) {
    if (!this.accoudee || def.accoudee) return def;
    // Certains ont leur version accoudée : avec le micro, par exemple
    const base = def.accoude ? ACTIONS.songeuse : ACTIONS.accoudee;
    return {
      ...base, chant: def.chant, ...def.accoude, duree: def.duree, f: Math.min(def.f, 1.6), visage: def.visage, yeux: def.yeux, regard: def.regard,
      corps(t, s, m) { const r = immobile(); def.corps?.(t, r, m); base.corps(t, s, m); s.tete.addScaledVector(r.tete, 0.6); },
    };
  }

  jouer(nom) {
    const def = this.adapter(ACTIONS[nom]), miroir = !def.conduit && Math.random() < 0.5;
    for (const c of this.couches) c.duree = Math.min(c.duree, c.t);
    // Le bras mène, l'avant-bras puis la main suivent
    const [bras, avant] = def.plier ? [0.85, 1.9] : [1, 0.88];
    this.couches.push({
      nom, def, miroir, t: 0, phase: 0, duree: def.duree ? hasard(...def.duree) : Infinity, k: 0,
      g: miroir ? def.d : def.g, d: miroir ? def.g : def.d,
      corps: new Ressort(0, def.f, 1), bras: new Ressort(0, def.f * bras, 0.82), avant: new Ressort(0, def.f * avant, 0.82), main: new Ressort(0, def.f * 0.76, 0.9),
    });
  }

  get action() { return this.couches.at(-1); }

  /** Choisit la suite quand un mouvement se termine, ou tout de suite si l'humeur a changé. */
  enchainer(humeur, reduit, assise, accoudee) {
    const c = this.action, bascule = assise !== this.surSiege || accoudee !== this.accoudee, change = humeur !== this.humeur || bascule;
    if (this.portee || (this.geste && !bascule) || (!change && c.t < c.duree)) return;
    this.surSiege = assise;
    this.accoudee = accoudee;
    const { fond, extra, entree = {} } = this.avecPoireau(humeur, { ...HUMEURS[humeur], ...(assise && HUMEURS[humeur].assise), ...(accoudee && { entree: {}, ...HUMEURS[humeur].tete }) });
    const liste = reduit ? fond.slice(0, 1) : !change && fond.includes(c.nom) && Math.random() < 0.6 && extra.length ? extra : fond;
    const autres = liste.filter((nom) => nom !== c?.nom);
    this.jouer((change && !reduit && entree[this.humeur]) || auHasard(autres.length ? autres : liste));
    this.humeur = humeur;
  }

  avecPoireau(humeur, { fond, extra = [], ...reste }) {
    const plus = this.miku ? DE_MIKU[humeur] : null;
    return { ...reste, fond: [...fond, ...plus?.fond ?? []], extra: [...extra, ...plus?.extra ?? []] };
  }

  /** Pendant qu'on la déplace à la souris. */
  porter(actif) {
    if (actif === this.portee) return;
    this.portee = actif;
    if (actif) this.jouer("portee"); else this.action.duree = this.action.t;
  }

  /** Joue une danse lue par lireVmd(), une fois, ou l'arrête avec null. horloge : où elle en est, en secondes ; sinon, elle compte seule. */
  danser(vmd, horloge = null) {
    if (vmd) Object.assign(this, { danse: new Danse(vmd, this.mesures, this.os), pas: 0, horloge, coupee: false }); else this.coupee = true;
  }

  /** La danse se fond par-dessus le reste, au début et à la fin. */
  suivreLaDanse(dt) {
    if (!this.danse) return null;
    this.pas = this.horloge?.() ?? this.pas + dt;
    const fini = this.coupee || this.pas > this.danse.duree - 0.4, k = clamp(this.enDanse.pas(fini || this.portee || this.geste ? 0 : 1, dt), 0, 1), t = clamp(this.pas, 0, this.danse.duree);
    for (const { reglage, frein, force } of this.volants) {
      reglage.dragForce = frein + (Math.max(frein, 0.92) - frein) * k;
      reglage.gravityPower = force + 0.6 * reglage.stiffness * k;
    }
    if (fini && k < 0.004) { this.danse = null; return null; }
    this.danseQuats ??= Object.fromEntries(Object.keys(this.quats).map((n) => [n, new Q4()]));
    const m = this.mesures, bassin = this.danse.poser(t, this.danseQuats);
    for (const nom in this.quats) this.quats[nom].slerp(this.danseQuats[nom], k);
    // Elle danse sur place : seul ce qui dépasse un pas est retenu
    const p = this.os.hips.position, s = this.v0 ? -1 : 1, vers = bassin.sub(m.hanches);
    p.x += (this.hanchesRepos.x + s * vers.x - p.x) * k; p.y += (this.hanchesRepos.y + vers.y - p.y) * k; p.z += (this.hanchesRepos.z + s * vers.z - p.z) * k;
    this.vrm.scene.rotation.y = this.face + this.angle * (1 - k);
    return { k, ...this.danse.visageA(t) };
  }

  /** Un signe de la main, sauf si elle est occupée à marcher, à grimper ou si on la tient. */
  saluer() { if (!this.portee && !this.geste) this.jouer("coucou"); }

  /** Une action demandée. La promenade s'est arrêtée avant ; duree : le temps qu'elle attend. */
  agir(nom, duree) {
    if (this.portee || this.geste) return;
    this.jouer(nom);
    this.action.duree = Math.min(this.action.duree, duree);
  }

  /** Un mouvement joyeux, aux mêmes conditions que le salut. Assise, elle ne peut qu'applaudir. */
  caresser() { if (!this.portee && !this.geste) this.jouer(this.surSiege ? "applaudit" : auHasard(["saute", "applaudit", "tour"])); }

  /** Ce que la promenade lui fait faire : un mouvement conduit, ou null ; sens : -1 vers la gauche de l'écran, 1 vers la droite. */
  conduire(geste, sens) {
    this.sens = sens || this.sens;
    if (geste === this.geste) return;
    const enLAir = this.geste === "saut" || this.geste === "chute";
    this.geste = geste;
    if (geste) { this.portee = false; this.jouer(geste); }
    else if (enLAir && !this.surSiege) this.jouer("recoit");
    else this.action.duree = this.action.t;
  }

  /** etat : { humeur, energie, ecart (des pieds, en hauteurs de personnage), reduit (mouvements réduits), assise, accoudee, regard: { x, y } (angles) }. */
  avancer(dt, etat) {
    this.enchainer(etat.humeur, etat.reduit, Boolean(etat.assise), Boolean(etat.accoudee));
    this.t += dt;
    const { mesures: m, t } = this, calme = etat.reduit ? 0.3 : 1, s = immobile();

    // Vie de fond : respiration, balancement, changement de jambe d'appui
    const souffle = Math.sin(t * TAU * 0.24 + 0.4 * Math.sin(t * 0.31));
    s.buste.x -= 0.02 * souffle; s.tete.x += 0.01 * souffle; s.epaules[0] += 0.025 * souffle; s.epaules[1] += 0.025 * souffle;
    if (t > this.prochainAppui) {
      this.prochainAppui = t + hasard(4, 9);
      this.appuiCible = Math.random() < 0.2 ? 0 : -Math.sign(this.appuiCible || Math.random() - 0.5) * hasard(0.5, 1);
    }
    s.appui = this.appui.pas(this.appuiCible * calme, dt) + 0.2 * calme * flot(t * 0.75, 0);
    s.tete.z += 0.045 * calme * flot(t * 0.5, 1.1); s.tete.y += 0.05 * calme * flot(t * 0.55, 3.3); s.tete.x += 0.02 * calme * flot(t * 0.7, 5.1);
    s.buste.y += 0.04 * calme * flot(t * 0.42, 2.2); s.lacet += 0.06 * calme * flot(t * 0.33, 0.8);

    const rythme = HUMEURS[this.humeur].rythme?.(etat.energie) ?? 1;
    for (const c of this.couches) {
      const actif = c.t < c.duree ? 1 : 0, r = immobile();
      c.t += dt;
      c.phase += dt * (HUMEURS[this.humeur].fond.includes(c.nom) ? rythme : 1) * (etat.reduit ? 0.4 : 1);
      // Accoudée, un bras va droit d'une pose à l'autre : sinon, entre les deux, il retomberait le long du corps
      const tenu = this.accoudee && c.def.accoudee ? 1 : actif;
      c.k = c.corps.pas(actif, dt); c.kb = c.bras.pas(tenu, dt); c.ka = c.avant.pas(tenu, dt); c.km = c.main.pas(tenu, dt);
      c.def.corps?.(c.phase, r, m);
      ajouter(s, r, c.k * (etat.reduit ? 0.5 : 1), c.miroir);
      c.pirouette = r.tour > 0 && r.tour < TAU;
    }
    const n = this.action, arrivee = this.accoudee && Math.min(n.kb, n.ka, n.km) > 0.998 && n.t > 1;
    this.couches = this.couches.filter((c) => c === n || c.pirouette || (!arrivee || Math.abs(c.k) > 0.004) && Math.max(...[c.k, c.kb, c.ka, c.km].map(Math.abs)) > 0.004);
    if (etat.reduit) s.saut = 0;
    // Accoudée, ses coudes ne glissent pas sur la barre : tout le corps est tranquille
    if (this.accoudee) { for (const n of ["saut", "pli", "appui", "lacet", "tour"]) s[n] = 0; s.buste.y *= 0.3; s.buste.z *= 0.3; }
    // Assise, le bassin ne bouge plus : seuls le haut du corps et les jambes qui pendent vivent encore
    s.assise = this.assise.pas(this.surSiege && !this.portee ? 1 : 0, dt);
    const debout = clamp(1 - s.assise, 0, 1);
    for (const n of ["saut", "pli", "appui", "tour"]) s[n] *= debout;
    // Assise, de trois quarts ; conduite, tournée vers là où elle va
    const { def: { cap = 0, conduit } } = this.action, mene = this.conduite.pas(conduit ? 1 : 0, dt);
    s.appui *= 1 - mene;
    s.lacet = s.lacet * (0.35 + 0.65 * debout) * (1 - mene) + this.cap.pas(this.portee ? 0 : (cap || 0.55 * (this.surSiege ? 1 : s.assise)) * this.sens, dt);
    this.jambes += dt * 2.4 * (HUMEURS[this.humeur].jambes ?? 1) ** 0.5 * rythme;
    s.balance = (HUMEURS[this.humeur].jambes ?? 1) * calme * (1 - debout);

    // En tournant sur elle-même, elle piétine : ses pieds ne glissent pas
    const angle = s.lacet + s.tour, ecart = Math.abs(tourne(angle - this.angle));
    this.angle = angle;
    this.marche += ecart * 4;
    pas(s, this.marche, 0.022 * this.pietine.pas(clamp(ecart / dt / 0.7, 0, 1), dt) * debout * (1 - mene));
    this.vrm.scene.rotation.y = this.face + angle;
    // La jambe qui ne porte pas se relâche, pied un peu ouvert
    const libre = s.pieds[s.appui > 0 ? 1 : 0], relache = Math.min(1, Math.abs(s.appui));
    libre.x += 0.008 * relache; libre.z += 0.018 * relache; libre.lacet += 0.22 * relache;

    const pieds = this.ecart.pas(etat.ecart, dt);
    // En marche, les pieds se posent presque l'un devant l'autre, et assise, les genoux restent serrés, même si on lui a écarté les jambes
    const serre = this.serre.pas(this.action.def.serre ?? 0, dt);
    for (const p of s.pieds) p.x += pieds * (1 - serre) * debout - 0.4 * serre * m.cheville.x / m.sommet;

    // La tête reste tournée vers le point regardé, les yeux font le reste ; sauf quand le mouvement la fait regarder ailleurs
    for (const { reglage, force, vers: repos } of this.jupe) {
      reglage.gravityPower = force + 3 * reglage.stiffness * s.assise;
      reglage.gravityDir.copy(repos).lerp(v3(Math.sin(angle), -0.3, Math.cos(angle)), clamp(s.assise, 0, 1));
    }
    const { def } = this.action, a = this.attention.pas(def.libre ? 0 : 1, dt), vers = tourne(etat.regard.x - angle) * Math.max(0, Math.cos(angle));
    this.direction = angle + s.tete.y + s.buste.y;
    s.tete.x -= a * this.tangage.pas(clamp(etat.regard.y, -0.6, 0.5) * 0.5, dt);
    s.tete.y += a * this.lacet.pas(clamp(vers * 0.6, -0.55, 0.55), dt);
    for (const n of ["saut", "pli"]) s[n] *= m.sommet;

    this.poserCorps(s);
    this.poserBras(calme);
    this.tenir(dt);
    const danse = this.suivreLaDanse(dt);
    for (const nom in this.quats) {
      const os = this.os[nom], q = this.quats[nom];
      if (os && this.v0) os.quaternion.set(-q.x, q.y, -q.z, q.w); else os?.quaternion.copy(q);
    }
    // Rire les yeux fermés, oui, mais pas trop longtemps
    const visage = danse?.k > 0.5 ? (danse.rire > 0.5 ? "joie" : "content") : def.visage === "joie" && this.action.t % 5 > 2.2 ? "content" : def.visage;
    const clin = this.clignement(), chant = danse ? danse.voyelles && { poids: danse.voyelles } : def.chant?.(this.action.phase);
    this.parole = this.bouche?.() ?? null;
    this.visage.avancer(dt, visage, Math.max(danse?.clin ?? clin, this.fermeture.pas(danse ? 0 : def.yeux ?? 0, dt)), this.parole ?? chant ?? null);

    const { humanoid, lookAt, nodeConstraintManager, springBoneManager, materials } = this.vrm;
    humanoid.update();
    lookAt?.update(dt);
    nodeConstraintManager?.update();
    // Les ressorts avancent par pas fixes : même allure quel que soit le nombre d'images par seconde
    for (this.reste = Math.min(this.reste + dt, 0.1); this.reste >= PAS - 1e-4; this.reste -= PAS) springBoneManager?.update(PAS);
    for (const matiere of materials ?? []) matiere.update?.(dt);
  }

  /** L'objet apparaît quand la main arrive en place, et disparaît quand elle repart. Pendant une danse, elle a les mains vides. */
  tenir(dt) {
    const c = this.action, mains = {};
    for (const [cote, cle, i] of COTES) mains[cote] = !this.danse && c[cle] && c.t < c.duree && c.kb > 0.6 && c.t > 0.25 ? POSES[c[cle]](this.mesures, c.phase, i) : null;
    this.objets.avancer(dt, mains);
  }

  clignement() {
    const c = this.clin;
    if (c.debut < 0 && this.t > c.prochain) c.debut = this.t;
    const u = this.t - c.debut;
    if (c.debut < 0) return 0;
    if (u > 0.23) { c.debut = -1; c.prochain = this.t + hasard(1.7, 6.2); return 0; }
    return u < 0.1 ? smoothstep(u, 0, 0.07) : 1 - smoothstep(u, 0.1, 0.23);
  }

  poserCorps(s) {
    const m = this.mesures, q = this.quats, roulis = s.appui * 0.05;       // le bassin s'incline, le buste compense
    const met = (nom, x, y, z) => q[nom].setFromEuler(_e.set(x, y, z, "YXZ"));
    // Pour chaque os : sa part des mouvements du buste, et de l'arrondi du dos
    const etages = this.os.upperChest ? [["spine", 0.35, -0.3], ["chest", 0.35, 0.5], ["upperChest", 0.3, 0.8]] : this.os.chest ? [["spine", 0.45, -0.1], ["chest", 0.55, 1.1]] : [["spine", 1, 1]];
    for (const [nom, k, rond] of etages) met(nom, s.buste.x * k + s.dos * rond, s.buste.y * k, (s.buste.z - roulis * 1.5) * k);
    const tx = s.tete.x - s.buste.x * 0.6, ty = s.tete.y - s.buste.y * 0.7, tz = s.tete.z - s.buste.z * 0.4 + roulis * 0.4;
    met("neck", tx * 0.4 + s.dos * 0.35, ty * 0.4, tz * 0.4); met("head", tx * 0.6 - s.dos * 1.25 - s.bassin.x * 0.8, ty * 0.6, tz * 0.6);
    met("leftShoulder", 0, 0, s.epaules[0]); met("rightShoulder", 0, 0, -s.epaules[1]);

    // Bassin, puis jambes par cinématique inverse : les pieds restent au sol
    const dx = s.appui * m.sommet * 0.016, longueur = (m.J1 + m.J2) * 0.9995;
    const chevilles = COTES.map(([, , i]) => {
      const c = i ? -1 : 1, p = s.pieds[i];
      const debout = v3(c * (m.cheville.x + p.x * m.sommet), m.cheville.y + s.saut + p.haut * m.sommet, m.cheville.z + p.z * m.sommet);
      // Assise : cuisse vers l'avant, tibia qui pend et se balance
      const a = 0.12 + 0.2 * s.balance * Math.sin(this.jambes + i * Math.PI);
      const pend = v3(c * (m.cuisse.x * 0.7 + p.x * m.sommet), m.cuisse.y - 0.08 * m.J1 - m.J2 * Math.cos(a), m.cuisse.z + 0.99 * m.J1 + m.J2 * Math.sin(a));
      return debout.lerp(pend, s.assise);
    });
    // Pieds écartés, le bassin descend : les jambes ne s'étirent pas. En marche, c'est le pied arrière qui se décolle un peu plus tôt
    const atteinte = (p, i) => p.y + Math.sqrt(Math.max(0, longueur ** 2 - (p.x - (i ? -1 : 1) * m.cuisse.x - dx) ** 2 - (p.z - m.cuisse.z) ** 2)) - m.cuisse.y + 0.03 * m.sommet * s.pieds[i].dirige;
    const dy = Math.min(-0.004 * m.sommet - s.pli + s.saut, ...chevilles.map(atteinte));
    const hanches = this.os.hips.position.copy(this.hanchesRepos);
    hanches.x += this.v0 ? -dx : dx; hanches.y += dy;
    met("hips", s.pli * 0.4 / m.sommet + s.bassin.x, s.buste.y * -0.15 + s.bassin.y, roulis + s.bassin.z);
    _q2.copy(q.hips).invert();
    for (const [cote, , i] of COTES) {
      const c = i ? -1 : 1;
      const haut = v3(c * m.cuisse.x, m.cuisse.y, m.cuisse.z).sub(m.hanches).applyQuaternion(q.hips).add(m.hanches).add(v3(dx, dy, 0));
      const n = chevilles[i].sub(haut), d = clamp(n.length(), m.J1 * 0.6, longueur), p = s.pieds[i];
      n.normalize();
      const cosA = clamp((m.J1 ** 2 + d * d - m.J2 ** 2) / (2 * m.J1 * d), -1, 1), pole = Z.clone().addScaledVector(n, -n.z).normalize();
      const d1 = n.clone().multiplyScalar(cosA).addScaledVector(pole, Math.sqrt(1 - cosA * cosA)), d2 = n.clone().multiplyScalar(d).addScaledVector(d1, -m.J1).normalize();
      const cuisse = new Q4().setFromUnitVectors(m.versGenou, d1), tibia = new Q4().setFromUnitVectors(m.versCheville, d2);
      q[`${cote}UpperLeg`].copy(_q2).multiply(cuisse);
      q[`${cote}LowerLeg`].copy(cuisse).invert().multiply(tibia);
      q[`${cote}Foot`].copy(tibia).invert().multiply(_q.setFromEuler(_e.set(clamp(s.saut / m.sommet * 6 + p.haut * 9 + 0.35 * s.assise, 0, 0.7) * (1 - p.dirige) + p.angle, c * p.lacet, 0, "YXZ")));
    }
  }

  poserBras(calme) {
    const m = this.mesures, q = this.quats, { ik, t } = this;
    for (const [cote, cle, i] of COTES) {
      const melanger = (pose, kb, ka, km) => {
        resoudreBras(m, pose, cle === "d", ik);
        q[`${cote}UpperArm`].slerp(ik.haut, kb); q[`${cote}LowerArm`].slerp(ik.avant, ka); q[`${cote}Hand`].slerp(ik.main, km);
        for (const n of this.doigts[cote]) q[n].slerp(this.formes[cote + pose.forme][n], clamp(km, 0, 1));
      };
      const repos = POSES.repos(m);
      repos.main.x += m.B * 0.012 * calme * flot(t * 0.8, 1 + i * 2); repos.main.z += m.B * 0.025 * calme * flot(t * 0.65, 4 + i * 3);
      melanger(repos, 1, 1, 1);
      for (const c of this.couches) if (c[cle]) melanger(POSES[c[cle]](m, c.phase, i), c.kb, c.ka, c.km);
      q[`${cote}UpperArm`].premultiply(_q.copy(q[`${cote}Shoulder`]).invert());       // les cibles ne suivent pas l'épaule
    }
  }
}
