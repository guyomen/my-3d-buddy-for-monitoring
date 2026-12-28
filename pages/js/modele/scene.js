// Affiche un modèle VRM sur fond transparent. Adapté de my-3d-friend-for-school, du même auteur.
// Il reste à l'écran toute la journée : textures réduites, peu d'images par seconde, rien quand la page est cachée.
import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { VRMLoaderPlugin, VRMUtils } from "@pixiv/three-vrm";
import { Corps } from "./corps.js";
import { ACTIONS } from "./mouvements.js";
import { Ressort, hasard, v3 } from "./squelette.js";

const IMAGES_PAR_SECONDE = 25, EN_PROMENADE = 60, TEXTURE_MAX = 512, CHAMP = 24;
const PIEDS = -0.05;                           // le bas de l'image, sous les pieds, en hauteurs de personnage
const { clamp, lerp } = THREE.MathUtils;
const DEMI_CHAMP = Math.tan(THREE.MathUtils.degToRad(CHAMP / 2));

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
  await alleger(vrm.scene);
  return vrm;
}

/** octets : le fichier .vrm. La toile est dimensionnée par la feuille de style. */
export async function creerModele(toile, octets) {
  const vrm = await charger(octets), corps = new Corps(vrm), m = corps.mesures;
  const rendu = new THREE.WebGLRenderer({ canvas: toile, alpha: true, antialias: true, powerPreference: "low-power" });
  rendu.setClearColor(0, 0);
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(CHAMP, 1, 0.05, 60), cible = new THREE.Object3D();
  const soleil = new THREE.DirectionalLight("#fffaf3", Math.PI * 0.8);
  soleil.position.set(0.6, 1.3, 2);
  scene.add(soleil, new THREE.AmbientLight("#ffffff", 0.6), cible, vrm.scene);
  if (vrm.lookAt) vrm.lookAt.target = cible;

  const reduit = matchMedia("(prefers-reduced-motion: reduce)"), recul = new Ressort(0, 1.4, 1), suivi = new Ressort(0, 0.9, 1);
  const visage = v3(0, m.oeil.y, m.faceZ), saccade = { x: 0, y: 0, prochaine: 1 }, ailleurs = v3(0, 0, 1);
  const souris = { x: 0, y: 0, t: -100, k: new Ressort(0, 1.1, 1), vue: v3(0, 0, 0) };
  const siege = m.cuisse.y - m.epaisseur;
  let humeur = "tranquille", energie = 0, ecart = 0, assise = false, t = 0, cote = 1, bas = 0, repos = 1;

  function cadrer(dt) {
    // Les pieds en bas de l'image ; en alerte, la place des bras levés et du saut
    const haut = m.sommet * 1.06, leve = Math.max(haut, m.E.y + 0.6 * m.B + 1.25 * m.paume + 0.08 * m.sommet);
    const h = haut + (leve - haut) * recul.pas(corps.recul ?? 0, dt), sol = PIEDS * m.sommet, mini = 2.1 * (m.E.x + 0.62 * m.B) / camera.aspect;
    repos = Math.max(haut - sol, mini);
    // Debout, les pieds ne bougent pas dans l'image quand la caméra recule ; assise, c'est le siège
    const part = (siege - sol) / repos, a = clamp(corps.assise.x, 0, 1);
    cote = lerp(Math.max(h - sol, mini), Math.max(repos, (h - siege) / (1 - part)), a);
    bas = lerp(sol, siege - part * cote, a);
    const d = cote / 2 / DEMI_CHAMP, y = bas + cote / 2;
    camera.position.set(0, y + d * 0.055, d);                 // légère plongée
    camera.lookAt(0, y, 0);
    camera.near = d * 0.2; camera.far = d * 6;
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
  }
  /** Où portent ses yeux : vers vous, vers la souris si elle bouge, ou là où le mouvement en cours les envoie. */
  function regarder(dt) {
    if (t > saccade.prochaine) Object.assign(saccade, { prochaine: t + hasard(0.7, 2.6), x: hasard(-0.035, 0.035), y: hasard(-0.02, 0.02) });
    const { regard } = corps.action.def, point = cible.position.copy(camera.position);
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
    cadrer(dt);
    corps.avancer(dt, { humeur, energie, ecart, assise, reduit: reduit.matches, regard: regarder(dt) });
  }
  const dessiner = () => rendu.render(scene, camera);
  function tailler() {
    const { clientWidth: largeur, clientHeight: hauteur } = toile;
    if (!largeur || !hauteur) return;
    rendu.setPixelRatio(Math.max(devicePixelRatio, 1.5));      // des traits fins, même en petit
    rendu.setSize(largeur, hauteur, false);
    camera.aspect = largeur / hauteur;
    cadrer(0);
    dessiner();
  }

  corps.avancer(1 / 60, { humeur, energie, ecart, reduit: true, regard: { x: 0, y: 0 } });
  vrm.springBoneManager?.reset();
  for (let i = 0; i < 40; i++) avancer(1 / 60);                // la pose est prise et les cheveux sont retombés à la première image
  await rendu.compileAsync(scene, camera);
  const taille = new ResizeObserver(tailler);
  taille.observe(toile);
  tailler();
  let avant = performance.now(), tours = 0, boucle = 0;
  // Quand sa fenêtre avance, il faut autant d'images que de pas de la fenêtre : sinon, les pieds tremblent sur place
  const suivante = () => { boucle = setTimeout(tour, 1000 / (corps.geste || Math.abs(corps.assise.v) > 0.02 ? EN_PROMENADE : IMAGES_PAR_SECONDE)); };
  function tour() {
    suivante();
    if (document.hidden || (humeur === "repos" && ++tours % 2)) return;       // deux fois moins d'images pendant la sieste
    const maintenant = performance.now(), dt = Math.min((maintenant - avant) / 1000, 0.1);
    avant = maintenant;
    avancer(dt);
    dessiner();
  }
  suivante();

  return {
    changer(nouvel) { ({ humeur, energie, ecart = 0, assise = false } = nouvel); },
    /** À quelle hauteur de l'image, depuis le bas (1 : toute l'image). C'est par là que la promenade la pose sur une fenêtre. allure : en images par seconde. */
    reperes() {
      const part = (y) => (y - PIEDS * m.sommet) / repos;
      return { pieds: part(0), siege: part(siege), prise: part(m.prise + 0.3 * m.paume), tete: part(m.sommet), allure: m.pas.allure * Math.sin(ACTIONS.marche.cap) * m.sommet / repos };
    },
    conduire(geste, sens) { corps.conduire(geste, sens); },
    /** x, y : la souris dans la page, en pixels. */
    regarder(x, y) {
      const r = toile.getBoundingClientRect(), hauteur = (visage.y - bas) / cote;       // celle des yeux, dans l'image
      Object.assign(souris, { x: (x - r.x - r.width / 2) / r.height, y: (r.bottom - y) / r.height - hauteur, t });
      corps.porter(false);
    },
    porter() { corps.porter(true); },
    saluer() { corps.saluer(); },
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
