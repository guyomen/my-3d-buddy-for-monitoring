// Affiche un modèle VRM sur fond transparent. Adapté de my-3d-friend-for-school, du même auteur.
// Il reste à l'écran toute la journée : textures réduites, peu d'images par seconde, rien quand la page est cachée.
import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { VRMLoaderPlugin, VRMUtils } from "@pixiv/three-vrm";
import { Corps } from "./corps.js";
import { Ressort, flot, hasard, v3 } from "./squelette.js";

const IMAGES_PAR_SECONDE = 25, TEXTURE_MAX = 512, CHAMP = 24;
const DEMI_CHAMP = Math.tan(THREE.MathUtils.degToRad(CHAMP / 2));
const COUCOU = [40, 120];                      // secondes entre deux signes de la main, quand tout va bien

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
  const visage = v3(0, m.oeil.y, m.faceZ), saccade = { x: 0, y: 0, prochaine: 1 };
  let humeur = null, energie = 0, t = 0, coucou = 2;

  function cadrer(dt) {
    // Les pieds en bas de l'image ; en alerte, la place des bras levés et du saut
    const haut = m.sommet * 1.03, leve = Math.max(haut, m.E.y + 0.6 * m.B + 1.25 * m.paume + 0.07 * m.sommet);
    const h = haut + (leve - haut) * recul.pas(corps.recul ?? 0, dt), bas = -0.03 * m.sommet, large = 2.1 * (m.E.x + 0.62 * m.B);
    const cote = Math.max(h - bas, large), d = cote / 2 / DEMI_CHAMP, y = bas + cote / 2;
    camera.position.set(0, y + d * 0.055, d);                 // légère plongée
    camera.lookAt(0, y, 0);
    camera.near = d * 0.2; camera.far = d * 6;
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
  }
  function regarder(dt) {
    if (t > saccade.prochaine) Object.assign(saccade, { prochaine: t + hasard(0.7, 2.6), x: hasard(-0.035, 0.035), y: hasard(-0.02, 0.02) });
    const ailleurs = corps.action.def.regard, k = suivi.pas(ailleurs ? 0.7 + 0.2 * flot(t * 0.8, 2) : 0, dt);
    cible.position.copy(camera.position);
    if (ailleurs) cible.position.lerp(v3(ailleurs[0] * 0.62, ailleurs[1] * 0.42, 1).multiplyScalar(m.sommet).add(visage), k);
    const d = cible.position.clone().sub(visage), loin = d.length();
    cible.position.x += saccade.x * loin; cible.position.y += saccade.y * loin;       // un regard fixe paraît sans vie
    cible.updateMatrixWorld();
    return { x: Math.atan2(d.x, Math.max(0.01, d.z)), y: Math.atan2(d.y, Math.hypot(d.x, d.z)) * (0.35 + 0.65 * k) };
  }
  function avancer(dt) {
    t += dt;
    if (corps.action.t >= corps.action.duree) corps.jouer(humeur);       // le signe de la main est fini
    if (humeur === "tranquille" && t > coucou) { coucou = t + hasard(...COUCOU); corps.jouer("coucou"); }
    cadrer(dt);
    corps.avancer(dt, { energie, reduit: reduit.matches, regard: regarder(dt) });
  }
  const dessiner = () => rendu.render(scene, camera);
  function tailler() {
    const cote = toile.clientWidth;
    if (!cote) return;
    rendu.setPixelRatio(Math.max(devicePixelRatio, 1.5));      // des traits fins, même en petit
    rendu.setSize(cote, cote, false);
    dessiner();
  }

  corps.jouer("tranquille");
  humeur = "tranquille";
  corps.avancer(1 / 60, { energie: 0, reduit: true, regard: { x: 0, y: 0 } });
  vrm.springBoneManager?.reset();
  for (let i = 0; i < 40; i++) avancer(1 / 60);                // la pose est prise et les cheveux sont retombés à la première image
  await rendu.compileAsync(scene, camera);
  const taille = new ResizeObserver(tailler);
  taille.observe(toile);
  tailler();
  let avant = performance.now(), tours = 0;
  const boucle = setInterval(() => {
    if (document.hidden || (humeur === "repos" && ++tours % 2)) return;       // deux fois moins d'images pendant la sieste
    const maintenant = performance.now(), dt = Math.min((maintenant - avant) / 1000, 0.1);
    avant = maintenant;
    avancer(dt);
    dessiner();
  }, 1000 / IMAGES_PAR_SECONDE);

  return {
    changer(nouvel) {
      energie = nouvel.energie;
      if (nouvel.humeur !== humeur) { humeur = nouvel.humeur; corps.jouer(humeur); }
    },
    avancer, dessiner,
    liberer() {
      clearInterval(boucle);
      taille.disconnect();
      const images = [...textures(vrm.scene)].map((x) => x.image);
      VRMUtils.deepDispose(vrm.scene);
      for (const image of images) image?.close?.();
      rendu.dispose();
      rendu.forceContextLoss();                                // rend tout de suite la mémoire de la carte graphique
    },
  };
}
