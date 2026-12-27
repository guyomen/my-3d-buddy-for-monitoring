"""Ce que dit le personnage. Des phrases écrites d'avance : aucune IA, donc rien à charger sur la carte graphique."""
import random
from string import Formatter

ETATS = {
    "tranquille": [
        "Tout va bien ! Le processeur est à {cpu_temperature}. ♪",
        "La la la… tout est calme ici ♪",
        "Rien à signaler, je garde un œil sur tout !",
        "Carte graphique à {gpu_temperature}, processeur à {cpu_temperature} : parfait !",
    ],
    "repos": [
        "Zzz… il ne se passe rien… zzz…",
        "Petite sieste. Je me réveille si ça chauffe !",
        "Zzz… {cpu_temperature}… il fait bon… zzz…",
    ],
    "occupe:cpu": [
        "Au travail ! Le processeur est à {cpu_charge} ♪",
        "Ça calcule, ça calcule ! {cpu_charge} de charge, {cpu_temperature}.",
    ],
    "occupe:gpu": [
        "La carte graphique donne tout : {gpu_charge} ! ♪",
        "Tu joues, ou c'est une IA ? Carte graphique à {gpu_charge}, {gpu_temperature}.",
    ],
    "occupe:cpu+gpu": [
        "Tout le monde travaille ! Processeur {cpu_charge}, carte graphique {gpu_charge} ♪",
        "À fond, à fond ! Je surveille les températures.",
    ],
    "deconnecte": ["Je ne vois plus les capteurs… LibreHardwareMonitor est-il lancé ?"],
}

PROBLEMES = {
    "cpu_temperature": (
        ["Ouh, il fait chaud… Le processeur est à {cpu_temperature}."],
        ["Ça brûle ! Processeur à {cpu_temperature} ! Ferme ce qui tourne à fond et vérifie les ventilateurs."]),
    "gpu_temperature": (
        ["La carte graphique chauffe : {gpu_temperature}. Un peu d'air ?"],
        ["Trop chaud ! Carte graphique à {gpu_temperature} ! Mets le jeu en pause."]),
    "gpu_point_chaud": (
        ["Le point le plus chaud de la carte graphique est à {gpu_point_chaud}."],
        ["Point chaud de la carte graphique à {gpu_point_chaud} ! Il faut la laisser refroidir."]),
    "disque_temperature": (
        ["Le disque a chaud : {disque_temperature}."],
        ["Le disque surchauffe : {disque_temperature} ! Arrête les grosses copies."]),
    "ram": (
        ["Ma tête est pleine… La mémoire est occupée à {ram}."],
        ["Plus de place ! Mémoire à {ram} ! Ferme un programme ou des onglets."]),
    "memoire_virtuelle": (
        ["La mémoire virtuelle se remplit : {memoire_virtuelle}. Ferme ce qui ne sert plus."],
        ["Mémoire virtuelle à {memoire_virtuelle} ! Enregistre ton travail, un programme pourrait se fermer."]),
    "gpu_memoire": (
        ["La mémoire de la carte graphique est pleine : {gpu_memoire}. Ça peut ramer."],
        ["La mémoire de la carte graphique déborde : {gpu_memoire} !"]),
    "disque_espace": (
        ["Le disque est presque plein : {disque_espace}. Un peu de ménage ?"],
        ["Il n'y a plus de place sur le disque : {disque_espace} occupés !"]),
}


def sujet(resultat):
    """Ce dont il faut parler : tant qu'il ne change pas, on garde la même phrase un moment."""
    if resultat["problemes"]:
        probleme = resultat["problemes"][0]
        return f"{probleme['mesure']}:{probleme['niveau']}"
    return f"occupe:{'+'.join(resultat['occupes'])}" if resultat["etat"] == "occupe" else resultat["etat"]


def possibles(cle):
    mesure, _, niveau = cle.partition(":")
    return PROBLEMES[mesure][int(niveau) - 1] if mesure in PROBLEMES else ETATS[cle]


def valeurs(mesures):
    return {nom: f"{v:.0f} °C" if nom.endswith(("temperature", "point_chaud")) else f"{v:.0f} %"
            for nom, v in mesures.items() if v is not None}


def dicible(modele, textes):
    return all(champ is None or champ in textes for _, champ, _, _ in Formatter().parse(modele))


def choisir(cle, mesures, precedente=None, hasard=random):
    """Une phrase à trous qui n'utilise que des mesures disponibles, différente de la précédente si possible."""
    choix = [m for m in possibles(cle) if dicible(m, valeurs(mesures))]
    return hasard.choice([m for m in choix if m != precedente] or choix or ["…"])


def dire(modele, mesures):
    """Remplie à chaque relevé : la bulle donne toujours le même chiffre que les jauges."""
    textes = valeurs(mesures)
    return modele.format(**textes) if dicible(modele, textes) else None
