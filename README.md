# Vigie

Un petit personnage, en pixel art ou en 3D, flotte sur le bureau et surveille le PC : températures, charge, mémoire, disque. Sa couleur
dit s'il a chaud : bleu, vert, jaune, rouge, puis mauve quand c'est trop.

Il y en a trois, à choisir par un clic droit, *Personnage* :

- **Gabie**, la petite vigie du grand mât, dont les cheveux changent de couleur ;
- **Aurélie**, la méduse maître-nageuse, qui change de couleur tout entière ;
- **Mini Miku**, dont le voyant du casque change de couleur.

Vous pouvez aussi ajouter [vos propres modèles 3D](#personnages-en-3d). La taille se choisit au même endroit : *Taille*, de
petite à géante.

Elles font la sieste quand il ne se passe rien, s'agitent quand le PC travaille, transpirent quand ça chauffe, s'emmêlent quand
la place manque et paniquent quand c'est grave.

## Installer

Téléchargez [**Vigie-setup.exe**](https://github.com/guyomen/my-3d-buddy-for-monitoring/releases/latest/download/Vigie-setup.exe)
(Windows 10 ou 11) et lancez-le ; pas besoin d'être administrateur. Il n'est pas signé : si Windows affiche un avertissement,
cliquez sur *Informations complémentaires*, puis *Exécuter quand même*. Il propose aussi d'installer
[LibreHardwareMonitor](#librehardwaremonitor), qui lit les capteurs : répondez oui, sauf si vous l'avez déjà.

Pour mettre à jour, installez la nouvelle version par-dessus. Vos réglages et vos modèles 3D, dans `%APPDATA%\Vigie`, restent en
place, même après une désinstallation.

## Utiliser

- **Glisser** : la déplacer. Elle retient sa place.
- **Survoler** : sa bulle, avec les températures du moment. Sinon, elle ne parle que quand quelque chose change.
- **Cliquer** : les jauges et les courbes.
- **Clic droit**, ou l'icône près de l'horloge : la cacher, la lancer avec Windows, les réglages, quitter…

Les clics à côté d'elle vont à la fenêtre du dessous.

## LibreHardwareMonitor

Il faut [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases) : c'est lui qui lit les
capteurs, et la vigie le lit sur `http://127.0.0.1:8085/data.json`.

L'installateur de la vigie s'en occupe, si vous répondez oui : il télécharge la version officielle dans
`C:\Program Files\LibreHardwareMonitor` et la règle. Il reste à répondre *OK* quand LibreHardwareMonitor demande d'installer
PawnIO, son pilote.

Pour le faire à la main, une seule fois :

1. Extrayez-le dans `C:\Program Files`, lancez-le **en administrateur** et acceptez le pilote PawnIO.
2. Dans *Options*, cochez *Remote Web Server > Run*, *Start Minimized* et *Run On Windows Startup*.

Ensuite, il démarre avec Windows. La vigie, qui n'a besoin d'aucun droit, le lance s'il ne répond pas quand elle démarre. S'il
se fige, elle le dit : clic droit, *Relancer LibreHardwareMonitor*.

- Son serveur n'a pas de mot de passe : un programme, ou une page web ouverte sur ce PC, peut lire les capteurs et changer la
  vitesse des ventilateurs. N'ouvrez pas le port 8085 dans le pare-feu.
- Désinstaller la vigie ne le retire pas : décochez *Run On Windows Startup*, quittez-le, puis effacez son dossier.

## Personnages en 3D

Clic droit, *Personnage*, *Ajouter un modèle 3D…* : choisissez un fichier `.vrm`, il apparaît aussitôt et reste dans le menu. Il
garde ses couleurs ; la température se lit à la lueur qui l'entoure. Il change de pose, s'étire, danse quand le PC travaille, et
suit la souris des yeux.

Ses options sont dans le clic droit, *Modèle 3D* :

- [son mode](#les-modes) : ce qu'il fait sur le bureau ;
- *Lueur selon la température* : décochez-la si vous n'en voulez pas, par exemple avec [une LED](#une-led-qui-suit-la-température-facultatif-pour-bricoleurs) ;
- *Écart des pieds*, si ses jambes se touchent : retenu pour chaque modèle.

Aucun modèle n'est fourni ici. Où en trouver :

| | |
|---|---|
| [VRoid Studio](https://vroid.com/en/studio) | Logiciel gratuit pour créer le sien et l'exporter en `.vrm` |
| [VRoid Hub](https://hub.vroid.com/) | Personnages partagés par leurs auteurs, avec un compte pixiv ; tous ne se téléchargent pas |
| [Open Source Avatars](https://www.opensourceavatars.com/) | Personnages gratuits, en téléchargement direct ; licence selon la collection |
| [Booth](https://booth.pm/en/search/VRM) | Boutique japonaise, gratuite ou payante selon l'article |

- Chaque modèle a ses conditions d'utilisation. La vigie montre l'auteur et la licence inscrits dans le fichier : lisez-les,
  surtout avant de partager quoi que ce soit.
- Le fichier est copié dans `%APPDATA%\Vigie\personnages` (*Ouvrir le dossier des modèles*). Son nom est celui du menu : vous
  pouvez le renommer, ou l'effacer pour retirer le personnage.
- Si le modèle a besoin d'images sur Internet, la vigie demande avant de les télécharger, une seule fois.

### Les modes

Clic droit, *Modèle 3D*. Les dessins, eux, restent où on les met.

- **Simple** : il reste où on le met.
- **Sur fenêtre** : posez-le sur le bord d'une fenêtre, ou sur la barre des tâches. Il s'y assoit, et la suit quand elle bouge.
- **Suis-moi** : il marche vers la souris et s'arrête à côté.
- **Aventure** : il se promène, saute d'une fenêtre à l'autre, les escalade, et s'assoit quand l'envie lui prend.
- **Chipie** : l'aventure, plus une bêtise de temps en temps. Il réduit la fenêtre où il se tient, la secoue ou surfe dessus.

En *Aventure* et en *Chipie*, il ne bouge plus si la souris est sur lui ou si le PC a un problème. Dans tous les modes, il s'arrête
quand une application est en plein écran. Il ne monte pas sur une fenêtre agrandie : il n'y a pas de place au-dessus.

Une chipie ne ferme jamais rien : un clic suffit pour tout remettre. Elle attend que personne ne touche au clavier ni à la souris,
et ne recommence pas avant 2 minutes. Pour amuser quelqu'un avec, installez-la avec son accord : la vigie voit les programmes
ouverts, et LibreHardwareMonitor ajoute un pilote au PC.

## Les humeurs

| Humeur | Quand (réglable) |
|---|---|
| Au repos | processeur et carte graphique sous 15 % pendant 2 minutes |
| Tranquille | rien de spécial |
| Au travail | processeur ou carte graphique au-dessus de 60 % |
| Attention | un premier seuil dépassé (processeur à 80 °C, RAM à 88 %…) |
| Alerte | un second seuil dépassé (processeur à 92 °C, RAM à 95 %…) |
| Capteurs introuvables | LibreHardwareMonitor ne répond plus |

Quand la mémoire se remplit, la bulle nomme les deux programmes qui en prennent le plus, et la page des mesures en donne la
liste (*Qui utilise la mémoire*). Ce qu'un projet lance est compté avec lui : `llama-server` apparaît sous le nom du projet
qui l'a démarré. La mémoire virtuelle ne déclenche une alerte que si Windows ne peut plus agrandir son fichier d'échange.

Un seuil doit être dépassé 6 secondes de suite : les pointes sont ignorées. Les réglages sont dans
`%APPDATA%\Vigie\config.toml` (menu *Réglages…*) ; relancez la vigie après une modification.

## Une LED qui suit la température (facultatif, pour bricoleurs)

La vigie peut colorer une vraie LED, posée à côté du PC. Tout le reste marche sans elle. Il faut, au choix :

- une carte ESP32 avec le projet [JDR-Station](https://github.com/guyomen/JDR-Station) ;
- votre propre montage, s'il répond comme lui à ces deux adresses, décrites dans
  [son protocole](https://github.com/guyomen/JDR-Station/blob/main/docs/protocol.md) :

  | Requête | Effet |
  |---|---|
  | `GET /api/fix?r=0&g=0&b=255&live=1` | affiche la couleur, et l'éteint si rien n'arrive pendant 10 secondes |
  | `GET /api/status` | ne change rien |

  Les deux répondent l'état de la LED :
  `{"mode":"fix","r":0,"g":0,"b":255,"live":true,"timeout":9.8}`, avec `"mode":"stop"` quand elle est éteinte.

Dans les réglages, section `[led]`, mettez `active = true` et l'adresse du montage.

| LED | Le PC |
|---|---|
| bleu, vert, jaune, rouge | de plus en plus chaud (paliers à 50, 60 et 70 °C avec les seuils d'origine) |
| mauve | attention, trop chaud ; clignotant : alerte |
| un éclair blanc toutes les 5 secondes | attention, mémoire ou disque presque plein ; blanc clignotant : alerte |
| éteinte | capteurs introuvables, ou vigie fermée |

Une couleur choisie à la main (`live` à `false`) est respectée. Pour rendre la LED à la vigie, éteignez-la.

## Compiler

`compiler.bat` fabrique `Vigie.exe`, qui se lance sans installation. Il faut, une seule fois :

```powershell
# PowerShell administrateur
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --source winget --override "--passive --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
# PowerShell normal
winget install --id Rustlang.Rustup -e --source winget
```

## Comment ça marche

La version de bureau est dans `bureau/` : du Rust, et [Tauri](https://v2.tauri.app/) pour les fenêtres.

- `capteurs.rs` lit LibreHardwareMonitor, `etat.rs` compare aux seuils et en déduit l'humeur, `phrases.rs` choisit ce qu'elle
  dit (des phrases écrites d'avance, sans IA), `moniteur.rs` répète tout ça toutes les 2 secondes.
- `led.rs` choisit la couleur de la LED et ne l'envoie que si elle change, ou pour la prolonger : la station l'éteint après
  10 secondes sans nouvelles.
- `memoire.rs` regroupe les processus de Windows par programme ou par projet.
- `fenetres.rs` : la fenêtre flottante, le menu, et la souris. La page envoie la silhouette du personnage ; 25 fois par
  seconde, on regarde si la souris est dessus pour rendre la fenêtre cliquable ou traversable.
- `promenade.rs` décide où va un modèle 3D, sans rien savoir de Windows : ses tests le font marcher des heures sur de faux
  bureaux. `ecran.rs` lit les vraies fenêtres, et fait les bêtises.
- Les pages sont dans `src/vigie/static/`, partagées avec la version web. `js/personnage.js` anime le personnage
  choisi ; le reste ne lui parle que par `changer({ personnage, humeur, chaleur, … })`.
- Pour ajouter un dessin : un fichier dans `js/personnages/`, une ligne dans `js/personnage.js` et une dans `fenetres.rs`.
- `js/modele/` affiche les modèles 3D, avec [three.js](https://threejs.org/) et [three-vrm](https://github.com/pixiv/three-vrm).
  Les mouvements sont écrits en code, dans `mouvements.js`, d'après les mesures du modèle. `modeles.rs` contrôle et range les fichiers.
- `node bureau/icones.mjs` refait l'icône de l'application, une longue-vue.

## Version web (Python)

La première version, dans le navigateur : `lancer.bat`, puis http://127.0.0.1:5070. Mêmes jauges, sans la liste des programmes ; réglages dans `config.toml`.
Elle sert aussi à voir une humeur sans chauffer le PC : `http://127.0.0.1:5070/?humeur=alerte` (`repos`, `tranquille`,
`occupe`, `attention`, `attention-place`, `alerte`, `alerte-place`, `deconnecte`).

## Tests

- `cargo test` et `cargo clippy --all-targets`, dans `bureau/`
- `uv run --extra dev pytest` et `uv run --extra dev ruff check .`

GitHub les relance à chaque envoi (`.github/workflows/ci.yml`). Pour publier une version : changez son numéro dans
`bureau/Cargo.toml` et `pyproject.toml`, lancez les tests (ils mettent à jour les deux fichiers `.lock`), puis envoyez le tag,
`v1.2.3` par exemple. GitHub fabrique alors l'installateur, l'essaie et crée la release, avec le texte de
`.github/release.md`.

## Licence

Le projet est dans le domaine public ([Unlicense](LICENSE)) : faites-en ce que vous voulez, sans garantie. Il a été écrit avec
une IA (Claude).

Gabie et Aurélie sont des personnages originaux. three.js et three-vrm, dans `src/vigie/static/vendor/`, gardent leur licence
(MIT), jointe à côté.

**Exception : Mini Miku**, un dessin de fan (`js/personnages/miku.js`), sans lien avec Crypton. *This software features an
adaptation of Hatsune Miku, © Crypton Future Media, Inc. 2007, licensed under a
[CC BY-NC](https://creativecommons.org/licenses/by-nc/3.0/).* Ce dessin est donc sous cette licence : pas d'usage commercial. Si
vous voulez vendre quelque chose à partir de ce projet, retirez-le.

L'application est gratuite : si on vous la vend, ou si vous la trouvez ailleurs que sur
[ce dépôt](https://github.com/guyomen/my-3d-buddy-for-monitoring), méfiez-vous.
