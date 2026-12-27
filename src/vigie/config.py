"""Lecture de config.toml, complété par les valeurs par défaut."""
import copy
import shutil
import tomllib
from pathlib import Path

RACINE = Path(__file__).resolve().parents[2]

DEFAUTS = {
    "serveur": {"hote": "127.0.0.1", "port": 5070, "navigateur": True},
    "capteurs": {"url": "http://127.0.0.1:8085/data.json", "intervalle": 2, "historique": 10},
    "etats": {"occupe": 60, "repos": 15, "delai": 6, "delai_repos": 120, "marge": 4},
    "seuils": {"cpu_temperature": [80, 92], "gpu_temperature": [80, 90], "gpu_point_chaud": [95, 105],
               "disque_temperature": [70, 80], "ram": [88, 95], "memoire_virtuelle": [90, 97],
               "gpu_memoire": [97], "disque_espace": [90, 96]},
}


class ConfigInvalide(ValueError):
    """config.toml illisible ou incohérent ; le message dit quoi corriger."""


def nombre(valeur):
    return isinstance(valeur, (int, float)) and not isinstance(valeur, bool)


def verifier(cfg):
    for section in ("capteurs", "etats"):
        for cle, valeur in cfg[section].items():
            if cle != "url" and not (nombre(valeur) and valeur > 0):
                raise ConfigInvalide(f"config.toml, [{section}] {cle} : un nombre positif est attendu.")
    for mesure, seuils in cfg["seuils"].items():
        if mesure not in DEFAUTS["seuils"]:
            raise ConfigInvalide(f"config.toml, [seuils] {mesure} : mesure inconnue "
                                 f"({', '.join(DEFAUTS['seuils'])}).")
        if not (isinstance(seuils, list) and len(seuils) <= 2 and all(map(nombre, seuils))
                and seuils == sorted(seuils)):
            raise ConfigInvalide(f"config.toml, [seuils] {mesure} : [attention, alerte] est attendu, "
                                 "du plus petit au plus grand.")
    return cfg


def charger(racine=RACINE):
    fichier, exemple = racine / "config.toml", racine / "config.toml.example"
    if not fichier.exists() and exemple.exists():
        shutil.copyfile(exemple, fichier)
    cfg = copy.deepcopy(DEFAUTS)
    if fichier.exists():
        try:
            lu = tomllib.loads(fichier.read_text(encoding="utf-8"))
        except tomllib.TOMLDecodeError as e:
            raise ConfigInvalide(f"config.toml est illisible : {e}") from e
        for section, valeurs in lu.items():
            if section not in cfg or not isinstance(valeurs, dict):
                raise ConfigInvalide(f"config.toml : section [{section}] inconnue ({', '.join(cfg)}).")
            cfg[section].update(valeurs)
    return verifier(cfg)
