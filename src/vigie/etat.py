"""De mesures brutes à un état : repos, tranquille, occupe, attention ou alerte.

Le personnage ne connaît que cet état : c'est le point de branchement du futur modèle 3D.
"""
import math

NIVEAUX = {1: "attention", 2: "alerte"}


class Palier:
    """Un seuil qui ne se déclenche qu'après plusieurs relevés de suite, et ne retombe que nettement en dessous.

    On compte des relevés, pas des secondes : après une mise en veille du PC, l'attente repart normalement."""

    def __init__(self, seuil, releves, marge):
        self.seuil, self.releves, self.marge = seuil, max(1, releves), marge
        self.actif, self.suite = False, 0

    def observer(self, valeur):
        if valeur is None:
            self.actif, self.suite = False, 0
        elif self.actif:
            self.actif = valeur >= self.seuil - self.marge
            self.suite = 0
        else:
            self.suite = self.suite + 1 if valeur >= self.seuil else 0
            self.actif = self.suite >= self.releves
        return self.actif


class Surveillant:
    def __init__(self, cfg):
        etats, intervalle = cfg["etats"], cfg["capteurs"]["intervalle"]
        delai, marge = math.ceil(etats["delai"] / intervalle), etats["marge"]
        self.paliers = {mesure: [Palier(s, delai, marge) for s in seuils] for mesure, seuils in cfg["seuils"].items()}
        self.travail = {qui: Palier(etats["occupe"], delai, 15) for qui in ("cpu", "gpu")}
        # Palier inversé : le repos, c'est une charge qui reste *sous* le seuil
        self.calme = Palier(-etats["repos"], math.ceil(etats["delai_repos"] / intervalle), 10)

    def observer(self, mesures):
        niveaux = {}
        for mesure, paliers in self.paliers.items():
            franchis = [n for n, palier in enumerate(paliers, 1) if palier.observer(mesures.get(mesure))]
            if franchis:
                niveaux[mesure] = max(franchis)
        occupes = [qui for qui, palier in self.travail.items() if palier.observer(mesures.get(f"{qui}_charge"))]
        charges = [c for c in (mesures.get("cpu_charge"), mesures.get("gpu_charge")) if c is not None]
        calme = self.calme.observer(-max(charges) if charges else None)
        # Le plus grave d'abord ; à égalité, l'ordre de config.toml
        problemes = [{"mesure": m, "niveau": n} for m, n in sorted(niveaux.items(), key=lambda mn: -mn[1])]
        if problemes:
            etat = NIVEAUX[problemes[0]["niveau"]]
        elif occupes:
            etat = "occupe"
        else:
            etat = "repos" if calme else "tranquille"
        return {"etat": etat, "problemes": problemes, "occupes": occupes}
