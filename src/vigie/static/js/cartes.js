// Les cartes de jauges : une par composant. Gris tant que tout va bien ; la couleur n'apparaît qu'avec un problème.
import { el } from "./dom.js";
import { debit, degres, ghz, go, goSur, pourcent, tours, watts } from "./format.js";

const present = (...textes) => textes.filter((t) => t && !t.startsWith("—")).join(" · ");
const jauge = (mesure, nom, part, texte) => ({ mesure, nom, part, texte });

function decrire(r) {
  const cartes = [];
  if (r.cpu) cartes.push({ titre: "Processeur", serie: "cpu", modele: r.cpu.nom, jauges: [
    jauge("cpu_temperature", "Température", r.cpu.temperature, degres(r.cpu.temperature)),
    jauge("cpu_charge", "Charge", r.cpu.charge, pourcent(r.cpu.charge)),
  ], infos: present(ghz(r.cpu.frequence), watts(r.cpu.puissance)) });
  if (r.gpu) cartes.push({ titre: "Carte graphique", serie: "gpu", modele: r.gpu.nom, jauges: [
    jauge("gpu_temperature", "Température", r.gpu.temperature, degres(r.gpu.temperature)),
    jauge("gpu_charge", "Charge", r.gpu.charge, pourcent(r.gpu.charge)),
    jauge("gpu_memoire", "Mémoire", r.gpu.memoire, goSur(r.gpu.memoire_utilisee, r.gpu.memoire_totale)),
  ], infos: present(r.gpu.point_chaud && `point chaud ${degres(r.gpu.point_chaud)}`, watts(r.gpu.puissance),
    r.gpu.ventilateur === 0 ? "ventilateur arrêté" : tours(r.gpu.ventilateur)) });
  if (r.ram) cartes.push({ titre: "Mémoire", serie: "ram", jauges: [
    jauge("ram", "RAM", r.ram.charge, goSur(r.ram.utilisee, r.ram.totale)),
    ...(r.virtuelle ? [jauge("memoire_virtuelle", "Virtuelle", r.virtuelle.charge, goSur(r.virtuelle.utilisee, r.virtuelle.totale))] : []),
  ], infos: r.virtuelle ? "virtuelle : RAM + fichier d'échange" : "" });
  for (const d of r.disques) cartes.push({ titre: "Disque", serie: "disque", modele: d.nom, jauges: [
    jauge("disque_temperature", "Température", d.temperature, degres(d.temperature)),
    jauge("disque_espace", "Espace occupé", d.espace, pourcent(d.espace)),
  ], infos: present(d.libre != null && `${go(d.libre)} libres`, d.lecture != null && `lecture ${debit(d.lecture)}`, d.ecriture != null && `écriture ${debit(d.ecriture)}`) });
  for (const c of cartes) c.jauges = c.jauges.filter((j) => j.part != null);
  return cartes;
}

function construire(carte) {
  const titre = el("h2", { texte: carte.titre });
  if (carte.serie) titre.prepend(el("span", { classe: "cle", style: `--serie: var(--${carte.serie})` }));
  const jauges = carte.jauges.map((j) => {
    const rempli = el("div", { classe: "rempli" }), valeur = el("span", { classe: "valeur" });
    const signe = el("span", { classe: "pastille signe", texte: "!", "aria-hidden": "true" });
    const piste = el("div", { classe: "piste", role: "meter", "aria-label": `${carte.titre}, ${j.nom}`, "aria-valuemin": 0, "aria-valuemax": 100 }, rempli);
    return { rempli, valeur, piste, bloc: el("div", { classe: "jauge" }, el("div", { classe: "ligne" }, el("span", { texte: j.nom }), signe, valeur), piste) };
  });
  const infos = el("p", { classe: "infos" });
  return { jauges, infos, bloc: el("section", { classe: "carte" }, titre, ...(carte.modele ? [el("p", { classe: "modele", texte: carte.modele })] : []), ...jauges.map((j) => j.bloc), infos) };
}

export function creerCartes(conteneur) {
  let structure = "", cartes = [];
  return (releve, niveaux) => {
    const decrites = decrire(releve);
    // Le DOM n'est refait que si le matériel change : les jauges glissent au lieu de clignoter
    const nouvelle = JSON.stringify(decrites.map((c) => [c.titre, c.modele, c.jauges.map((j) => j.mesure)]));
    if (nouvelle !== structure) {
      structure = nouvelle;
      cartes = decrites.map(construire);
      conteneur.replaceChildren(...cartes.map((c) => c.bloc));
    }
    decrites.forEach((carte, i) => {
      cartes[i].infos.textContent = carte.infos;
      carte.jauges.forEach((j, k) => {
        const { rempli, valeur, piste, bloc } = cartes[i].jauges[k];
        const part = Math.min(100, Math.max(0, j.part));
        rempli.style.width = `${part}%`;
        valeur.textContent = j.texte;
        piste.setAttribute("aria-valuenow", Math.round(part));
        piste.setAttribute("aria-valuetext", j.texte);
        bloc.className = `jauge niveau-${niveaux[j.mesure] ?? 0}`;
      });
    });
  };
}
