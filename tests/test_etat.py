import pytest

from vigie import phrases
from vigie.config import DEFAUTS
from vigie.etat import Surveillant

NORMAL = {"cpu_temperature": 50, "cpu_charge": 30, "gpu_charge": 5}


def suite(surveillant, n, **valeurs):
    return [surveillant.observer({**NORMAL, **valeurs}) for _ in range(n)][-1]


def test_une_pointe_ne_declenche_rien(cfg):
    s = Surveillant(cfg)
    assert suite(s, 2, cpu_temperature=95)["etat"] == "tranquille"
    assert suite(s, 1)["etat"] == "tranquille"
    assert suite(s, 2, cpu_temperature=95)["etat"] == "tranquille"     # le compte est reparti de zéro


def test_chaleur_durable_puis_retombee(cfg):
    s = Surveillant(cfg)
    assert suite(s, 3, cpu_temperature=85)["etat"] == "attention"
    assert suite(s, 3, cpu_temperature=93) == {
        "etat": "alerte", "problemes": [{"mesure": "cpu_temperature", "niveau": 2}], "occupes": []}
    assert suite(s, 1, cpu_temperature=89)["etat"] == "alerte"         # sous le seuil, mais dans la marge
    assert suite(s, 1, cpu_temperature=87)["etat"] == "attention"
    assert suite(s, 1, cpu_temperature=75)["etat"] == "tranquille"


def test_le_plus_grave_passe_devant(cfg):
    r = suite(Surveillant(cfg), 3, cpu_temperature=85, ram=97, gpu_charge=99)
    assert r["etat"] == "alerte"
    assert [p["mesure"] for p in r["problemes"]] == ["ram", "cpu_temperature"]


def test_travail_et_repos(cfg):
    s = Surveillant(cfg)
    r = suite(s, 3, gpu_charge=90)
    assert (r["etat"], r["occupes"]) == ("occupe", ["gpu"])
    assert suite(s, 59, cpu_charge=5)["etat"] == "tranquille"
    assert suite(s, 1, cpu_charge=5)["etat"] == "repos"
    assert suite(s, 1, cpu_charge=20)["etat"] == "repos"               # un sursaut ne la réveille pas
    assert suite(s, 1, cpu_charge=40)["etat"] == "tranquille"


def test_capteur_absent_ou_seuil_vide(cfg):
    cfg["seuils"]["ram"] = []
    r = suite(Surveillant(cfg), 5, cpu_temperature=None, cpu_charge=None, gpu_charge=None, ram=99)
    assert (r["etat"], r["problemes"]) == ("tranquille", [])


TOUTES = {m: 50 for m in [*DEFAUTS["seuils"], "cpu_charge", "gpu_charge"]}
SUJETS = [*phrases.ETATS, *(f"{m}:{n}" for m in phrases.PROBLEMES for n in (1, 2))]


@pytest.mark.parametrize("sujet", SUJETS)
def test_toutes_les_phrases_se_disent(sujet):
    for modele in phrases.possibles(sujet):
        assert "{" not in phrases.dire(modele, TOUTES)


def test_chaque_seuil_a_ses_phrases():
    assert set(phrases.PROBLEMES) == set(DEFAUTS["seuils"])


def test_pas_de_phrase_sur_un_capteur_absent():
    for _ in range(20):
        assert "{" not in phrases.choisir("tranquille", {"cpu_temperature": None})
    assert phrases.dire("Il fait {cpu_temperature}", {}) is None
