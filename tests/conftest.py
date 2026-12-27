import copy

import pytest

from vigie.config import DEFAUTS


def capteur(genre, nom, valeur, brut=None):
    return {"Text": nom, "SensorId": f"/x/{genre}/{nom}", "Type": genre, "Value": valeur, "RawValue": brut or valeur,
            "Children": []}


def materiel(identifiant, nom, *enfants):
    # LibreHardwareMonitor range les capteurs par genre dans des nœuds sans identifiant
    return {"Text": nom, "HardwareId": identifiant, "Children": [{"Text": "Groupe", "Children": list(enfants)}]}


def arbre(cpu="58,0 °C", charge_cpu="29,9 %", charge_gpu="1,0 %", ram="63,2 %", virtuelle="80,1 %"):
    """Extrait d'une vraie réponse (i5-12600K, RX 6600 XT, Windows en français)."""
    return {"Text": "Sensor", "Children": [{"Text": "PC", "Children": [
        {"Text": "Carte mère", "HardwareId": "/motherboard", "Children": [
            materiel("/lpc/it8689e/0", "ITE IT8689E", capteur("Fan", "Fan #1", "827 RPM"),
                     capteur("Fan", "Fan #2", "0 RPM"), capteur("Temperature", "Temperature #1", "33,0 °C"))]},
        materiel("/intelcpu/0", "12th Gen Intel Core i5-12600K", capteur("Load", "CPU Total", charge_cpu),
                 capteur("Temperature", "Core Max", "52,0 °C"), capteur("Temperature", "CPU Package", cpu),
                 capteur("Clock", "Bus Speed", "99,6 MHz"), capteur("Clock", "P-Core #1", "4483,5 MHz"),
                 capteur("Power", "CPU Package", "45,4 W")),
        materiel("/vram", "Virtual Memory", capteur("Load", "Memory", virtuelle),
                 capteur("Data", "Memory Used", "30,3 GB"), capteur("Data", "Memory Available", "7,5 GB")),
        materiel("/ram", "Total Memory", capteur("Load", "Memory", ram), capteur("Data", "Memory Used", "18,2 GB"),
                 capteur("Data", "Memory Available", "13,5 GB")),
        materiel("/gpu-amd/0", "AMD Radeon RX 6600 XT", capteur("Load", "GPU Core", charge_gpu),
                 capteur("Temperature", "GPU Core", "49,0 °C"), capteur("Temperature", "GPU Hot Spot", "49,0 °C"),
                 capteur("SmallData", "GPU Memory Used", "6144,0 MB"), capteur("Fan", "GPU Fan", "0 RPM"),
                 capteur("SmallData", "GPU Memory Total", "8192,0 MB"), capteur("Power", "GPU Package", "6,0 W")),
        materiel("/nvme/0", "Samsung SSD 980 1TB", capteur("Load", "Used Space", "77,0 %"),
                 capteur("Temperature", "Composite Temperature", "44,0 °C"),
                 capteur("Temperature", "Critical Temperature", "84,0 °C"), capteur("Data", "Free Space", "230,2 GB"),
                 capteur("Data", "Total Space", "1000,2 GB"),
                 capteur("Throughput", "Write Rate", "4,4 MB/s", "4613734,4 B/s")),
    ]}]}


@pytest.fixture
def cfg():
    return copy.deepcopy(DEFAUTS)
