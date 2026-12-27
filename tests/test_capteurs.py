import pytest
from conftest import arbre, capteur, materiel

from vigie import capteurs


@pytest.mark.parametrize("texte, attendu", [
    ("58,0 °C", 58), ("58.5 °C", 58.5), ("-3,0 °C", -3), ("8192,0 MB", 8), ("2,0 KB/s", 2048),
    ("285206,2 B/s", 285206.2), ("0 RPM", 0), ("NaN", None), ("-", None), ("", None), (None, None)])
def test_convertir(texte, attendu):
    assert capteurs.convertir(texte) == attendu


def test_extraire_une_vraie_reponse():
    r = capteurs.extraire(arbre())
    assert r["cpu"] == {"nom": "12th Gen Intel Core i5-12600K", "charge": 29.9, "temperature": 58,
                        "puissance": 45.4, "frequence": 4483.5}
    assert (r["gpu"]["temperature"], r["gpu"]["memoire_totale"], r["gpu"]["memoire"]) == (49, 8, 75)
    assert r["ram"] == {"charge": 63.2, "utilisee": 18.2, "totale": 31.7}
    assert r["virtuelle"]["charge"] == 80.1           # /vram : mémoire virtuelle, pas celle de la carte graphique
    [disque] = r["disques"]
    assert disque["temperature"] == 44                # pas « Critical Temperature », qui est une limite
    assert disque["ecriture"] == 4613734.4
    assert r["ventilateurs"] == [{"nom": "Fan #1", "vitesse": 827}]


def test_mesures_absentes_et_pire_disque():
    racine = {"Children": [materiel("/amdcpu/0", "Ryzen", capteur("Temperature", "Core (Tctl/Tdie)", "61,0 °C")),
                           materiel("/hdd/0", "A", capteur("Load", "Used Space", "20,0 %")),
                           materiel("/ssd/0", "B", capteur("Load", "Used Space", "93,0 %"),
                                    capteur("Temperature", "Temperature", "0,0 °C"))]}
    m = capteurs.mesures(capteurs.extraire(racine))
    assert (m["cpu_temperature"], m["disque_espace"]) == (61, 93)
    assert m["gpu_temperature"] is m["ram"] is m["disque_temperature"] is None


def test_deux_cartes_graphiques_la_plus_grosse_gagne():
    petite = materiel("/gpu-intel-integrated/0", "UHD", capteur("SmallData", "GPU Memory Total", "128,0 MB"))
    grosse = materiel("/gpu-nvidia/0", "RTX", capteur("SmallData", "GPU Memory Total", "12288,0 MB"))
    for ordre in ([petite, grosse], [grosse, petite]):
        assert capteurs.extraire({"Children": ordre})["gpu"]["nom"] == "RTX"


def test_reponse_sans_capteur():
    with pytest.raises(capteurs.CapteursIndisponibles):
        capteurs.extraire({"Children": []})


def test_serveur_absent():
    with pytest.raises(capteurs.CapteursIndisponibles):
        capteurs.lire("http://127.0.0.1:9/data.json", delai=1)
