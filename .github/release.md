Un petit personnage flotte sur votre bureau et surveille le PC : températures, charge, mémoire, disque. Sa couleur dit s'il a chaud : bleu, vert, jaune, rouge, puis mauve quand c'est trop.

### Nouveau

- **Du son** : elle fait « dring » quand un minuteur sonne, joue quelques notes quand le PC a un problème, et babille ce qu'elle a à dire avec une petite voix de jeu vidéo. Pendant un jeu en plein écran, seuls les minuteurs et les alertes sonnent. Les sons et la voix se coupent séparément : clic droit, *Réglages…*, *Sons*.
- **Le mode Tête**, pour les modèles 3D : accoudé à la barre des tâches, une main qui pend, il ne montre que sa tête et ses épaules. À la souris, il glisse le long de la barre.
- **Plus de tailles** : de 50 à 300 %, et chaque personnage garde la sienne.
- **Lancée contre un bord**, elle se fâche en retombant.
- **Corrigé** : son menu et ses réglages ne passent plus derrière elle, et la lancer n'est plus pris pour une caresse.

Et depuis la 1.2.0 :

- **Une seule commande pour la faire parler et jouer** : `vigie.exe --action danser "Bravo !"`, ou `--action dire "Bravo !"` pour le texte seul. Elle remplace `--dire`, qui n'existe plus : [la liste des actions](https://github.com/guyomen/my-3d-buddy-for-monitoring#depuis-un-autre-programme).
- **Dans un terminal**, `vigie.exe --help` donne tout ce qu'on peut lui demander, et `vigie.exe --version` la version installée.
- **Corrigé** en 1.2.1 : après un geste trop vif, on ne pouvait plus la déplacer sans la relancer.

### Installer

1. Téléchargez **Vigie-setup.exe**, plus bas, et lancez-le (Windows 10 ou 11, sans droits d'administrateur).
2. Il n'est pas signé. Si Windows affiche un avertissement : *Informations complémentaires*, puis *Exécuter quand même*.
3. Il propose d'installer LibreHardwareMonitor, qui lit les capteurs. Répondez oui, puis *OK* quand celui-ci demande d'installer PawnIO, son pilote.

Pour mettre à jour, installez la nouvelle version par-dessus : vos réglages et vos modèles 3D restent en place.

### Ce qu'elle sait faire

- **Trois personnages** : Gabie, la petite vigie du grand mât ; Aurélie, la méduse maître-nageuse ; et Mini Miku.
- **Vos propres modèles 3D** : ajoutez un fichier `.vrm`. Il change de pose, danse quand le PC travaille et suit la souris des yeux.
- **Des humeurs** : la sieste quand il ne se passe rien, la panique quand c'est grave.
- **Les jauges et les courbes** : un clic sur le personnage. Quand la mémoire se remplit, il dit quels programmes la prennent.
- **Une vraie LED**, pour les bricoleurs, qui suit la température du PC.

Tout le reste se trouve par un clic droit sur le personnage : en changer, choisir sa taille, le lancer avec Windows…

### Bon à savoir

- Gratuit, open source (licence MIT), et écrit avec une IA (Claude).
- Le serveur de LibreHardwareMonitor n'a pas de mot de passe : [ce que ça veut dire](https://github.com/guyomen/my-3d-buddy-for-monitoring#librehardwaremonitor).
- Mini Miku est un dessin de fan, sans usage commercial. *This software features an adaptation of Hatsune Miku, © Crypton Future Media, Inc. 2007, licensed under a [CC BY-NC](https://creativecommons.org/licenses/by-nc/3.0/).*

[Le mode d'emploi complet](https://github.com/guyomen/my-3d-buddy-for-monitoring#readme)
