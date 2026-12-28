Un petit personnage flotte sur votre bureau et surveille le PC : températures, charge, mémoire, disque. Sa couleur dit s'il a chaud : bleu, vert, jaune, rouge, puis mauve quand c'est trop.

### Nouveau

- **Corrigé** : après un geste trop vif, on ne pouvait plus la déplacer sans la relancer. Toutes les versions d'avant sont touchées.
- **Une seule commande pour la faire parler et jouer** : `vigie.exe --action danser "Bravo !"`, ou `--action dire "Bravo !"` pour le texte seul. Elle remplace `--dire`, qui n'existe plus : changez-la dans vos scripts.
- **Dans un terminal**, `vigie.exe --help` donne tout ce qu'on peut lui demander, avec chaque action, et `vigie.exe --version` la version installée.
- **Le projet est sous licence MIT** : tout reste permis, en gardant le nom de l'auteur.

Et depuis la 1.1.0 :

- **Elle vous parle** : des minuteurs (clic droit, *Minuteur*), le bilan de vos parties en plein écran, un rappel de pause si vous voulez, et un mot quand une nouvelle version sort.
- **D'autres programmes peuvent la faire parler et jouer** : `vigie.exe --action danser "La compilation est finie"`. Quinze actions pour les modèles 3D, de *danser* à *réprimander* : [la liste](https://github.com/guyomen/my-3d-buddy-for-monitoring#depuis-un-autre-programme).
- **Une fenêtre des réglages** : clic droit, *Réglages…*. Les seuils, la LED et les annonces changent sans relancer la vigie.
- **Caressez-la** par quelques allers-retours de la souris, même pendant sa sieste. En promenade, vous pouvez aussi la lancer : elle rebondit.
- **La lueur des modèles 3D se désactive**, dans *Modèle 3D*, et le menu est mieux rangé.
- **Corrigé** : certains modèles 3D rétrécissaient en levant les bras.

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
