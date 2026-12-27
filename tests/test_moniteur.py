import pytest
from conftest import arbre

from vigie import config
from vigie.capteurs import CapteursIndisponibles
from vigie.moniteur import Moniteur
from vigie.serveur import creer_app


class Faux:
    """Remplace LibreHardwareMonitor : renvoie l'arbre courant, ou une panne s'il n'y en a pas."""
    def __init__(self, reponse):
        self.reponse = reponse

    def __call__(self, url):
        if self.reponse is None:
            raise CapteursIndisponibles("éteint")
        return self.reponse


def test_du_capteur_a_la_page(cfg):
    m = Moniteur(cfg, Faux(arbre(cpu="93,0 °C")))
    client = creer_app(m).test_client()
    assert client.get("/api/etat").json["etat"] == "deconnecte"        # avant le premier relevé
    for _ in range(3):
        m.relever()
    etat = client.get("/api/etat").json
    assert etat["etat"] == "alerte"
    assert "93 °C" in etat["phrase"]
    assert etat["mesures"]["gpu_memoire"] == 75
    historique = client.get("/api/historique").json
    assert (len(historique["points"]), historique["duree"], historique["points"][0]["cpu_temperature"]) == (3, 600, 93)
    assert historique["points"][0]["ram"] == 63.2                       # min. et max. du tableau
    assert "personnage" in client.get("/").text
    assert client.get("/js/main.js").status_code == client.get("/style.css").status_code == 200


def test_panne_puis_retour(cfg):
    faux = Faux(arbre())
    m = Moniteur(cfg, faux)
    m.relever()
    faux.reponse = None
    m.relever()
    m.relever()
    assert m.instantane()["etat"] == "tranquille"                      # deux relevés manqués : on garde le dernier
    m.relever()
    assert (m.instantane()["etat"], m.instantane()["releve"]) == ("deconnecte", None)
    assert "LibreHardwareMonitor" in m.instantane()["phrase"]
    faux.reponse = arbre()
    m.relever()
    assert m.instantane()["etat"] == "tranquille"
    assert len(m.historique()) == 2                                    # pas de point inventé pendant la panne


def test_la_phrase_suit_le_chiffre_sans_changer(cfg):
    faux = Faux(arbre(ram="96,0 %"))
    m = Moniteur(cfg, faux)
    for _ in range(3):
        m.relever()
    avant = m.instantane()["phrase"]
    faux.reponse = arbre(ram="97,0 %")
    m.relever()
    assert m.instantane()["phrase"] == avant.replace("96 %", "97 %") != avant


def test_historique_borne(cfg):
    cfg["capteurs"]["historique"] = 0.1
    m = Moniteur(cfg, Faux(arbre()))
    for _ in range(10):
        m.relever()
    assert len(m.historique()) == 3


def test_config_exemple_identique_aux_defauts(tmp_path):
    (tmp_path / "config.toml.example").write_bytes((config.RACINE / "config.toml.example").read_bytes())
    assert config.charger(tmp_path) == config.DEFAUTS
    assert (tmp_path / "config.toml").exists()


@pytest.mark.parametrize("texte, message", [
    ("[seuils]\nram = [95, 80]", "du plus petit au plus grand"), ("[seuils]\nrame = [80]", "mesure inconnue"),
    ("[capteurs]\nintervalle = 0", "nombre positif"), ("[seuil]\nram = [80]", "section"), ("[seuils", "illisible")])
def test_config_invalide(tmp_path, texte, message):
    (tmp_path / "config.toml").write_text(texte, encoding="utf-8")
    with pytest.raises(config.ConfigInvalide, match=message):
        config.charger(tmp_path)
