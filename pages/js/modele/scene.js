// Affiche un modèle VRM sur fond transparent. Adapté de my-3d-friend-for-school, du même auteur.
// Il reste à l'écran toute la journée : textures réduites, peu d'images par seconde, rien quand la page est cachée.
import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { VRMLoaderPlugin, VRMUtils } from "@pixiv/three-vrm";
import { Corps } from "./corps.js";
import { ACTIONS, accoudoir } from "./mouvements.js";
import { Ressort, hasard, v3 } from "./squelette.js";

const IMAGES_PAR_SECONDE = 25, EN_PROMENADE = 60, TEXTURE_MAX = 512, CHAMP = 24;
const DEBORD = 1.2;                            // la toile dépasse l'image vers le haut, pour les bras levés ; la même que dans les feuilles de style
const PIEDS = -0.05;                           // le bas de l'image, sous les pieds, en hauteurs de personnage
const RECUL = 0.35;                            // assise : de combien la limite entre devant et derrière recule en descendant
const DEMI_CHAMP = Math.tan(THREE.MathUtils.degToRad(CHAMP / 2));

// Assise ou accoudée, ses mains passent toujours devant le bord. Pour la coupe seulement, on les rapproche de la caméra
THREE.ShaderChunk.clipping_planes_pars_vertex += "\n#if NUM_CLIPPING_PLANES > 0\n\tattribute float devant;\n#endif";
THREE.ShaderChunk.clipping_planes_vertex += "\n#if NUM_CLIPPING_PLANES > 0\n\tvClipPosition *= 1.0 - 0.9 * devant;\n#endif";
function marquerLesMains(vrm) {
  const mains = new Set();
  for (const nom of ["leftHand", "rightHand"]) vrm.humanoid.getRawBoneNode(nom)?.traverse((os) => mains.add(os));
  vrm.scene.traverse(({ geometry, skeleton }) => {
    if (!skeleton || geometry.attributes.devant) return;
    const { skinIndex, skinWeight } = geometry.attributes, poids = new Float32Array(skinIndex.count);
    for (let i = 0; i < poids.length; i++) for (let j = 0; j < 4; j++) if (mains.has(skeleton.bones[skinIndex.getComponent(i, j)])) poids[i] += skinWeight.getComponent(i, j);
    geometry.setAttribute("devant", new THREE.BufferAttribute(poids, 1));
  });
}

function textures(racine) {
  const vues = new Set();
  racine.traverse((o) => {
    for (const m of [o.material ?? []].flat()) for (const x of [...Object.values(m), ...Object.values(m.uniforms ?? {}).map((u) => u.value)]) if (x?.isTexture) vues.add(x);
  });
  return vues;
}

/** Des textures de 2048 ou 4096 pixels prendraient des centaines de Mo pour un personnage haut comme la main. */
async function alleger(racine) {
  for (const source of new Set([...textures(racine)].map((x) => x.source))) {
    const image = source.data, k = TEXTURE_MAX / Math.max(image?.width ?? 0, image?.height ?? 0);
    if (!(image instanceof ImageBitmap) || k >= 1) continue;
    source.data = await createImageBitmap(image, {
      resizeWidth: Math.max(1, Math.round(image.width * k)), resizeHeight: Math.max(1, Math.round(image.height * k)), resizeQuality: "high",
      premultiplyAlpha: "none", colorSpaceConversion: "none",
    });
    source.needsUpdate = true;
    image.close();
  }
}

async function charger(octets) {
  const chargeur = new GLTFLoader();
  chargeur.register((p) => new VRMLoaderPlugin(p));
  const { scene, userData: { vrm } } = await chargeur.parseAsync(octets, "");
  if (!vrm) throw new Error("ce fichier n'est pas un personnage VRM");
  VRMUtils.removeUnnecessaryVertices(scene);
  VRMUtils.combineSkeletons(scene);
  VRMUtils.rotateVRM0(vrm);
  vrm.scene.traverse((o) => { o.frustumCulled = false; });
  marquerLesMains(vrm);
  await alleger(vrm.scene);
  return vrm;
}

/** octets : le fichier .vrm ; nom : celui du fichier. La toile est dimensionnée par la feuille de style. */
export async function creerModele(toile, octets, nom) {
  const vrm = await charger(octets), corps = new Corps(vrm, nom), m = corps.mesures;
  const rendu = new THREE.WebGLRenderer({ canvas: toile, alpha: true, antialias: true, powerPreference: "low-power" });
  rendu.setClearColor(0, 0);
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(CHAMP, 1, 0.05, 60), cible = new THREE.Object3D();
  const soleil = new THREE.DirectionalLight("#fffaf3", Math.PI * 0.8);
  soleil.position.set(0.6, 1.3, 2);
  scene.add(soleil, new THREE.AmbientLight("#ffffff", 0.6), cible, vrm.scene);
  if (vrm.lookAt) vrm.lookAt.target = cible;

  const reduit = matchMedia("(prefers-reduced-motion: reduce)"), suivi = new Ressort(0, 0.9, 1);
  const visage = v3(0, m.oeil.y, m.faceZ), saccade = { x: 0, y: 0, prochaine: 1 }, ailleurs = v3(0, 0, 1);
  const souris = { x: 0, y: 0, t: -100, k: new Ressort(0, 1.1, 1), vue: v3(0, 0, 0) };
  const coudes = ["leftLowerArm", "rightLowerArm"].map((nom) => vrm.humanoid.getRawBoneNode(nom)), ici = v3(0, 0, 0);
  // Accoudée à la barre des tâches, ou assise sur une fenêtre : au-dessus du bord, on voit tout ; au-dessous, seulement ce qui passe
  // devant
  const bord = accoudoir(m), dessus = new THREE.Plane(v3(0, 1, 0), 0), devant = new THREE.Plane(v3(0, 0, 1), 0);
  const cuisses = new THREE.Plane(v3(0, 1, 0), 0.01 * m.J1 - m.siege);      // assise, ses cuisses sont au-dessus : jamais coupées
  const EPAISSEUR = 0.02 * m.B;                                // de l'os du coude à la barre
  bord.y -= EPAISSEUR;
  let ventre = 0;                                              // devant lui, il n'y a que les bras
  for (let y = bord.y - 1.3 * m.paume - 0.1 * m.B; y < bord.y; y += m.sommet / 80) ventre = Math.max(ventre, m.relief(y));
  const DEVANT_LA_BARRE = Math.max(bord.z - 0.12 * m.B, ventre + 0.12 * m.B);
  let bas = PIEDS * m.sommet, debord = DEBORD, tete = false;
  let humeur = "tranquille", energie = 0, ecart = 0, assise = false, t = 0, cote = 1;

  // Les pieds en bas de l'image. La caméra ne bouge jamais : si elle reculait pour les bras levés, le personnage rétrécirait
  function cadrer(largeur, hauteur) {
    const image = hauteur / (debord = tete ? 1 : DEBORD);
    bas = tete ? bord.y - 1.3 * m.paume - 0.1 * m.B : PIEDS * m.sommet;
    cote = Math.max((m.sommet - bas) * (tete ? 1.12 : 1) + (tete ? 0 : 0.06 * m.sommet), 2.1 * (m.E.x + (tete ? 0.35 : 0.62) * m.B) * image / largeur);
    const d = cote / 2 / DEMI_CHAMP, y = bas + cote / 2;
    camera.position.set(0, y + (tete ? 0 : d * 0.055), d);    // légère plongée
    camera.lookAt(0, y, 0);
    camera.near = d * 0.2; camera.far = d * 6;
    camera.setViewOffset(largeur, image, 0, image - hauteur, largeur, hauteur);
    camera.updateMatrixWorld();
  }
  /** Où est le bord de la barre dans l'image, de -1 en bas à 1 en haut. */
  const hauteurDuBord = () => (bord.y - bas - cote / 2) / ((cote / 2 / DEMI_CHAMP - bord.z) * DEMI_CHAMP);
  /** À quelle hauteur de l'image est le bord où elle s'assoit, de 0 en bas à 1 en haut : ses cuisses y sont posées par le milieu. */
  function hauteurDuSiege() {
    ici.set(0, m.siege, m.cuisse.z + 0.35 * m.J1).applyMatrix4(camera.matrixWorldInverse);
    return (1 - ici.y / ici.z / DEMI_CHAMP) / 2;
  }
  /** Coupe à cette hauteur de l'image, de -1 en bas à 1 en haut. */
  function couper(hauteur) {
    const vers = v3(0, hauteur * DEMI_CHAMP, -1).applyQuaternion(camera.quaternion);
    dessus.normal.set(0, -vers.z, vers.y).normalize();          // le plan qui passe par la caméra et par le bord
    dessus.constant = -dessus.normal.dot(camera.position);
  }
  /** Assise, ce qui est derrière ses cuisses passe derrière la fenêtre. Le bord monte de ses pieds à son siège pendant qu'elle s'assoit. */
  function couperSousLeSiege() {
    if (tete) return;
    const k = THREE.MathUtils.clamp(corps.assise.x, 0, 1);
    couper(2 * THREE.MathUtils.lerp(-bas / cote, hauteurDuSiege(), k) - 1);
    if (k < 0.01) { devant.constant = 1000; return; }           // debout, tout se voit
    // La limite est au bout de ses cuisses, tournée comme elle. Vers les pieds, elle recule : une jambe qui se balance reste devant
    devant.normal.set(Math.sin(corps.angle), -RECUL, Math.cos(corps.angle));
    devant.constant = RECUL * m.siege - m.cuisse.z - THREE.MathUtils.lerp(-1.2, 0.7, k) * m.J1;
    devant.normalize();
  }
  /** La caméra suit les coudes : ils restent posés sur la barre pendant qu'elle respire. */
  function suivreLesCoudes() {
    if (!tete) return;
    // Aucun coude ne flotte : celui qu'on voit le plus haut est au bord, même s'il est plus loin que l'autre
    const d = camera.position.z, pente = hauteurDuBord() * DEMI_CHAMP;
    camera.position.y = Math.min(...coudes.map((os) => { os.getWorldPosition(ici); return ici.y - EPAISSEUR - pente * (d - ici.z); }));
    camera.updateMatrixWorld();
    couper(hauteurDuBord());
    devant.normal.set(0, 0, 1);
    devant.constant = -DEVANT_LA_BARRE;
  }
  /** En mode Tête, seuls ses bras passent devant : ni son buste, ni ses cheveux. */
  function choisirLesCoupes() {
    const bras = new Set([...m.bras].flatMap((o) => o.material));
    vrm.scene.traverse((o) => {
      for (const x of [o.material ?? []].flat()) Object.assign(x, { clippingPlanes: !tete ? [dessus, devant, cuisses] : bras.has(x) ? [dessus, devant] : [dessus], clipIntersection: true });
    });
  }
  /** Où portent ses yeux : vers vous, vers la souris si elle bouge, ou là où le mouvement en cours les envoie. */
  function regarder(dt) {
    if (t > saccade.prochaine) Object.assign(saccade, { prochaine: t + hasard(0.7, 2.6), x: hasard(-0.035, 0.035), y: hasard(-0.02, 0.02) });
    const { regard } = corps.danse ? {} : corps.action.def, point = cible.position.copy(camera.position);
    // Elle suit la souris un moment, puis revient à vous ; si la souris est tout près, elle ne la quitte pas des yeux
    const proche = Math.hypot(souris.x, souris.y) < 1.5, suivie = t - souris.t < 2.5 && (proche || t % 11 < 7);
    souris.vue.lerp(v3(souris.x * cote, souris.y * cote, 0.9 * cote).add(visage), 1 - Math.exp(-dt * 10));
    point.lerp(souris.vue, souris.k.pas(suivie && !regard ? 1 : 0, dt));
    if (regard) ailleurs.set(regard[0] * 0.62 * (corps.action.miroir ? -1 : 1), regard[1] * 0.42, 1).multiplyScalar(m.sommet).add(visage);
    point.lerp(ailleurs, suivi.pas(regard ? 0.85 : 0, dt));
    const d = point.clone().sub(visage), loin = d.length(), libre = 1 - corps.attention.x;
    if (libre > 0.01) point.lerp(v3(Math.sin(corps.direction) * loin, 0, Math.cos(corps.direction) * loin).add(visage), libre);
    point.x += saccade.x * loin; point.y += saccade.y * loin;       // un regard fixe paraît sans vie
    cible.updateMatrixWorld();
    return { x: Math.atan2(d.x, Math.max(0.01, d.z)), y: Math.atan2(d.y, Math.hypot(d.x, d.z)) };
  }
  function avancer(dt) {
    t += dt;
    corps.avancer(dt, { humeur, energie, ecart, assise, accoudee: tete, reduit: reduit.matches, regard: regarder(dt) });
    suivreLesCoudes();
    couperSousLeSiege();
  }
  const dessiner = () => rendu.render(scene, camera);
  function tailler() {
    const { clientWidth: largeur, clientHeight: hauteur } = toile;
    if (!largeur || !hauteur) return;
    rendu.setPixelRatio(Math.max(devicePixelRatio, 1.5));      // des traits fins, même en petit
    rendu.setSize(largeur, hauteur, false);
    cadrer(largeur, hauteur);
    dessiner();
  }

  rendu.localClippingEnabled = true;
  choisirLesCoupes();
  cadrer(1, 1);                                              // son regard en a besoin ; la vraie taille vient avec tailler()
  corps.avancer(1 / 60, { humeur, energie, ecart, reduit: true, regard: { x: 0, y: 0 } });
  vrm.springBoneManager?.reset();
  for (let i = 0; i < 40; i++) avancer(1 / 60);                // la pose est prise et les cheveux sont retombés à la première image
  await rendu.compileAsync(scene, camera);
  const taille = new ResizeObserver(tailler);
  taille.observe(toile);
  tailler();
  let avant = performance.now(), tours = 0, boucle = 0;
  // Quand sa fenêtre avance, il faut autant d'images que de pas de la fenêtre : sinon, les pieds tremblent sur place
  const suivante = () => { boucle = setTimeout(tour, 1000 / (corps.geste || corps.parole || corps.danse || Math.abs(corps.assise.v) > 0.02 ? EN_PROMENADE : IMAGES_PAR_SECONDE)); };
  function tour() {
    suivante();
    if (document.hidden || (humeur === "repos" && !corps.parole && !corps.danse && ++tours % 2)) return;       // deux fois moins d'images pendant la sieste
    const maintenant = performance.now(), dt = Math.min((maintenant - avant) / 1000, 0.1);
    avant = maintenant;
    avancer(dt);
    dessiner();
  }
  suivante();

  return {
    changer(nouvel) {
      const avant = tete;
      ({ humeur, energie, ecart = 0, assise = false, tete = false } = nouvel);
      if (tete === avant) return;
      choisirLesCoupes();
      for (let i = 0; i < 90; i++) avancer(1 / 30);          // la pose est prise tout de suite, sans qu'on voie ses bras traverser la barre
      tailler();
    },
    /** À quelle hauteur de l'image, depuis le bas (1 : toute la toile). C'est par là que la promenade la pose sur une fenêtre. allure : en toiles par seconde. */
    reperes() {
      if (tete) { const pieds = (1 + hauteurDuBord()) / 2; return { pieds, siege: pieds, prise: 1, tete: 0.92, allure: 0 }; }      // posée par les coudes
      const toute = cote * debord, part = (y) => (y - bas) / toute;
      return { pieds: part(0), siege: hauteurDuSiege() / debord, prise: part(m.prise + 0.3 * m.paume), tete: part(m.sommet), allure: m.pas.allure * Math.sin(ACTIONS.marche.cap) * m.sommet / toute };
    },
    conduire(geste, sens) { corps.conduire(geste, sens); },
    /** x, y : la souris dans la page, en pixels. */
    regarder(x, y) {
      const r = toile.getBoundingClientRect(), image = r.height / debord, hauteur = (visage.y - bas) / cote;       // celle des yeux, dans l'image
      Object.assign(souris, { x: (x - r.x - r.width / 2) / image, y: (r.bottom - y) / image - hauteur, t });
      corps.porter(false);
    },
    porter() { corps.porter(true); },
    saluer() { corps.saluer(); },
    danser(vmd, horloge) { if (!reduit.matches) corps.danser(vmd, horloge); return !reduit.matches; },
    parler(bouche) { if (!reduit.matches) corps.bouche = bouche; },
    agir(nom, duree) { if (!reduit.matches) corps.agir(nom, duree); },
    caresser() { if (!reduit.matches) corps.caresser(); },
    corps, avancer, dessiner,
    liberer() {
      clearTimeout(boucle);
      taille.disconnect();
      const images = [...textures(vrm.scene)].map((x) => x.image);
      VRMUtils.deepDispose(vrm.scene);
      for (const image of images) image?.close?.();
      rendu.dispose();
      rendu.forceContextLoss();                                // rend tout de suite la mémoire de la carte graphique
    },
  };
}
