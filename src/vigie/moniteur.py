"""La boucle de surveillance : relève les capteurs, en déduit l'état, garde l'historique des courbes."""
import logging
import threading
import time
from collections import deque

from . import capteurs, phrases
from .etat import Surveillant

JOURNAL = logging.getLogger(__name__)
ECHECS_TOLERES = 2        # relevés manqués (PC très chargé) avant d'annoncer que les capteurs ont disparu
DUREE_PHRASE = 40         # secondes avant de dire autre chose quand rien ne change


class Moniteur:
    def __init__(self, cfg, lire=capteurs.lire):
        self.cfg, self.lire = cfg, lire
        self.intervalle = cfg["capteurs"]["intervalle"]
        self.points = deque(maxlen=max(2, round(cfg["capteurs"]["historique"] * 60 / self.intervalle)))
        self.verrou, self.arret = threading.Lock(), threading.Event()
        self.surveillant = Surveillant(cfg)
        self.echecs, self.perdus = 0, False
        self.sujet, self.modele, self.age_phrase = None, None, 0
        self.dernier = {"t": time.time(), "etat": "deconnecte", "problemes": [], "occupes": [], "releve": None,
                        "mesures": {}, "phrase": "J'allume les capteurs…"}

    def relever(self):
        try:
            releve = capteurs.extraire(self.lire(self.cfg["capteurs"]["url"]))
        except capteurs.CapteursIndisponibles as e:
            self.manquer(e)
            return
        if self.perdus:
            JOURNAL.info("Capteurs retrouvés.")
        self.echecs, self.perdus = 0, False
        mesures = capteurs.mesures(releve)
        resultat = self.surveillant.observer(mesures)
        self.publier(resultat, mesures, releve)

    def manquer(self, erreur):
        self.echecs += 1
        if self.echecs <= ECHECS_TOLERES and self.dernier["releve"]:
            return
        if not self.perdus:
            JOURNAL.warning("LibreHardwareMonitor ne répond pas (%s) : %s", self.cfg["capteurs"]["url"], erreur)
        self.perdus = True
        self.surveillant = Surveillant(self.cfg)
        self.publier({"etat": "deconnecte", "problemes": [], "occupes": []}, {}, None)

    def publier(self, resultat, mesures, releve):
        sujet = phrases.sujet(resultat)
        self.age_phrase += self.intervalle
        if sujet != self.sujet or self.age_phrase >= DUREE_PHRASE or phrases.dire(self.modele, mesures) is None:
            self.modele = phrases.choisir(sujet, mesures, self.modele)
            self.sujet, self.age_phrase = sujet, 0
        t = time.time()
        with self.verrou:
            self.dernier = {"t": t, **resultat, "releve": releve, "mesures": mesures,
                            "phrase": phrases.dire(self.modele, mesures)}
            if releve:
                self.points.append({"t": t, **mesures})

    def instantane(self):
        with self.verrou:
            return self.dernier

    def historique(self):
        with self.verrou:
            return list(self.points)

    def boucle(self):
        while True:
            try:
                self.relever()
            except Exception:      # un relevé raté ne doit jamais arrêter la surveillance
                JOURNAL.exception("Relevé impossible")
            if self.arret.wait(self.intervalle):
                return

    def demarrer(self):
        threading.Thread(target=self.boucle, name="vigie", daemon=True).start()
