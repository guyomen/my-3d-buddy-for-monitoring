Un petit personnage flotte sur votre bureau et surveille le PC : températures, charge, mémoire, disque. Sa couleur dit s'il a chaud : bleu, vert, jaune, rouge, puis mauve quand c'est trop.

### Nouveau

**Elle fait l'audit de votre PC.** Clic droit, *Faire un audit…* : en quelques secondes, elle regarde les températures, la mémoire, les disques, les fichiers temporaires, les programmes au démarrage et quelques réglages de Windows.

- Pour chaque point à revoir : pourquoi, quoi faire, et ce qu'on risque. Souvent, un bouton *Ouvrir* mène au bon écran.
- Elle ne change et n'efface rien elle-même.

**Une IA peut l'expliquer avec des mots simples**, si vous le voulez. Elle tourne sur votre PC avec Ollama, qu'il faut installer à part, et demande une bonne carte graphique : [comment faire](https://github.com/guyomen/my-3d-buddy-for-monitoring#faire-un-audit). Sans elle, l'audit marche très bien.

L'audit reste sur votre PC, avec ou sans l'IA.

### Installer

1. Téléchargez **Vigie-setup.exe**, plus bas, et lancez-le (Windows 10 ou 11, sans droits d'administrateur).
2. Il n'est pas signé. Si Windows affiche un avertissement : *Informations complémentaires*, puis *Exécuter quand même*.
3. Il propose d'installer LibreHardwareMonitor, qui lit les capteurs. Répondez oui, puis *OK* quand celui-ci demande d'installer PawnIO, son pilote.

Pour mettre à jour, installez la nouvelle version par-dessus : vos réglages, vos modèles 3D et vos danses restent en place.

### Ce qu'elle sait faire

- **Trois personnages** : Gabie, la petite vigie du grand mât ; Aurélie, la méduse maître-nageuse ; et Mini Miku.
- **Vos propres modèles 3D** : ajoutez un fichier `.vrm`. Il change de pose, danse ou chante quand le PC travaille, et suit la souris des yeux.
- **Vos propres danses** : ajoutez un fichier `.vmd` et sa musique, votre modèle 3D les joue.
- **Des humeurs** : la sieste quand il ne se passe rien, la panique quand c'est grave.
- **Les jauges et les courbes** : un clic sur le personnage. Quand la mémoire se remplit, il dit quels programmes la prennent.
- **Un audit du PC**, à la demande : ce qui mérite d'être vu, et quoi faire.
- **Une page pour le téléphone**, sur le wifi de la maison : voir le PC, et lui laisser un message que la vigie dira.
- **Une vraie LED**, pour les bricoleurs, qui suit la température du PC.

Tout le reste se trouve par un clic droit sur le personnage : en changer, choisir sa taille, le lancer avec Windows…

### Bon à savoir

- Gratuit, open source (licence MIT), et écrit avec une IA (Claude).
- Le serveur de LibreHardwareMonitor n'a pas de mot de passe : [ce que ça veut dire](https://github.com/guyomen/my-3d-buddy-for-monitoring#librehardwaremonitor).
- Mini Miku est un dessin de fan, sans usage commercial. *This software features an adaptation of Hatsune Miku, © Crypton Future Media, Inc. 2007, licensed under a [CC BY-NC](https://creativecommons.org/licenses/by-nc/3.0/).*

[Le mode d'emploi complet](https://github.com/guyomen/my-3d-buddy-for-monitoring#readme)
