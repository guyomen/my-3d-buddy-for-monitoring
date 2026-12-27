"""Lecture des capteurs servis par LibreHardwareMonitor (data.json), ramenés à un relevé simple.

LibreHardwareMonitor tourne en administrateur et lit le matériel ; la vigie n'a donc besoin d'aucun droit.
"""
import json
import re
import urllib.request

# Valeurs mises en forme par LibreHardwareMonitor selon la langue de Windows : « 58,0 °C », « 278.5 KB/s »
VALEUR = re.compile(r"\s*(-?\d+(?:[.,]\d+)?)\s*(\S*)")
FACTEURS = {"MB": 1 / 1024, "TB": 1024,                                       # mémoire et disque : en Go
            "KB/s": 1024, "MB/s": 1024 ** 2, "GB/s": 1024 ** 3}               # débits : en octets par seconde
SANS_PROXY = urllib.request.build_opener(urllib.request.ProxyHandler({}))     # le serveur est sur ce PC


class CapteursIndisponibles(Exception):
    """LibreHardwareMonitor ne répond pas, ou pas avec des capteurs utilisables."""


def lire(url, delai=3):
    try:
        with SANS_PROXY.open(url, timeout=delai) as reponse:
            arbre = json.load(reponse)
    except (OSError, ValueError) as e:
        raise CapteursIndisponibles(str(e)) from e
    if not isinstance(arbre, dict):
        raise CapteursIndisponibles("réponse inattendue")
    return arbre


def convertir(texte):
    lu = VALEUR.match(texte or "")
    return float(lu[1].replace(",", ".")) * FACTEURS.get(lu[2], 1) if lu else None


def materiels(arbre):
    """[(identifiant, nom, {(type, nom du capteur): valeur})] ; chaque capteur va au matériel le plus proche."""
    trouves = []

    def parcourir(noeud, capteurs):
        if noeud.get("HardwareId"):
            capteurs = {}
            trouves.append((noeud["HardwareId"], noeud.get("Text", ""), capteurs))
        if noeud.get("SensorId"):
            valeur = convertir(noeud.get("RawValue") or noeud.get("Value"))
            if valeur is not None:
                capteurs.setdefault((noeud.get("Type"), noeud.get("Text")), valeur)
        for enfant in noeud.get("Children", []):
            parcourir(enfant, capteurs)

    parcourir(arbre, {})
    return trouves


def premier(capteurs, genre, *noms):
    return next((capteurs[genre, nom] for nom in noms if (genre, nom) in capteurs), None)


def temperature(capteurs, *noms):
    valeur = premier(capteurs, "Temperature", *noms)
    return valeur if valeur and valeur > 0 else None    # 0 °C : capteur muet


def part(utilise, total):
    return 100 * utilise / total if utilise is not None and total else None


def lire_cpu(nom, c):
    frequences = [v for (genre, capteur), v in c.items() if genre == "Clock" and capteur != "Bus Speed"]
    return {"nom": nom, "charge": premier(c, "Load", "CPU Total"),
            "temperature": temperature(c, "CPU Package", "Core (Tctl/Tdie)", "Core (Tctl)", "Core (Tdie)", "Core Max"),
            "puissance": premier(c, "Power", "CPU Package", "Package"),
            "frequence": max(frequences, default=None)}


def lire_gpu(nom, c):
    utilisee = premier(c, "SmallData", "GPU Memory Used", "D3D Dedicated Memory Used")
    totale = premier(c, "SmallData", "GPU Memory Total", "D3D Dedicated Memory Total")
    return {"nom": nom, "charge": premier(c, "Load", "GPU Core", "D3D 3D"),
            "temperature": temperature(c, "GPU Core"), "point_chaud": temperature(c, "GPU Hot Spot"),
            "memoire_utilisee": utilisee, "memoire_totale": totale, "memoire": part(utilisee, totale),
            "puissance": premier(c, "Power", "GPU Package", "GPU Power"),
            "ventilateur": premier(c, "Fan", "GPU Fan", "GPU Fan 1")}


def lire_memoire(c):
    utilisee, libre = premier(c, "Data", "Memory Used"), premier(c, "Data", "Memory Available")
    totale = utilisee + libre if utilisee is not None and libre is not None else None
    return {"charge": premier(c, "Load", "Memory"), "utilisee": utilisee, "totale": totale}


def lire_disque(nom, c):
    libre, total = premier(c, "Data", "Free Space"), premier(c, "Data", "Total Space")
    return {"nom": nom, "temperature": temperature(c, "Composite Temperature", "Temperature", "Temperature #1"),
            "espace": premier(c, "Load", "Used Space"), "libre": libre, "total": total,
            "lecture": premier(c, "Throughput", "Read Rate"), "ecriture": premier(c, "Throughput", "Write Rate")}


def extraire(arbre):
    releve = {"cpu": None, "gpu": None, "ram": None, "virtuelle": None, "disques": [], "ventilateurs": []}
    for identifiant, nom, c in materiels(arbre):
        famille = identifiant.strip("/").split("/")[0]
        if famille in ("intelcpu", "amdcpu"):
            releve["cpu"] = releve["cpu"] or lire_cpu(nom, c)
        elif famille.startswith("gpu"):
            gpu = lire_gpu(nom, c)     # plusieurs cartes : celle qui a le plus de mémoire, pas la puce intégrée
            if not releve["gpu"] or (gpu["memoire_totale"] or 0) > (releve["gpu"]["memoire_totale"] or 0):
                releve["gpu"] = gpu
        elif famille == "ram":
            releve["ram"] = lire_memoire(c)
        elif famille == "vram":        # « virtual RAM » : RAM + fichier d'échange, pas la mémoire de la carte graphique
            releve["virtuelle"] = lire_memoire(c)
        elif ("Load", "Used Space") in c or ("Load", "Total Activity") in c:
            releve["disques"].append(lire_disque(nom, c))
        elif famille == "lpc":
            releve["ventilateurs"] += [{"nom": capteur, "vitesse": v} for (genre, capteur), v in c.items()
                                       if genre == "Fan" and v > 0]
    if not (releve["cpu"] or releve["gpu"] or releve["ram"]):
        raise CapteursIndisponibles("aucun capteur dans la réponse")
    return releve


def mesures(releve):
    """Les valeurs suivies dans le temps et comparées aux seuils ; pour les disques, la pire."""
    def pire(cle):
        return max((d[cle] for d in releve["disques"] if d[cle] is not None), default=None)

    cpu, gpu = releve["cpu"] or {}, releve["gpu"] or {}
    return {"cpu_temperature": cpu.get("temperature"), "cpu_charge": cpu.get("charge"),
            "gpu_temperature": gpu.get("temperature"), "gpu_point_chaud": gpu.get("point_chaud"),
            "gpu_charge": gpu.get("charge"), "gpu_memoire": gpu.get("memoire"),
            "ram": (releve["ram"] or {}).get("charge"), "memoire_virtuelle": (releve["virtuelle"] or {}).get("charge"),
            "disque_temperature": pire("temperature"), "disque_espace": pire("espace")}
