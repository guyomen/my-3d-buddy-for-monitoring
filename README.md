# Vigie

Un petit personnage, en pixel art ou en 3D, flotte sur le bureau et surveille le PC : températures, charge, mémoire, disque. Sa couleur
dit s'il a chaud : bleu, vert, jaune, rouge, puis mauve quand c'est trop.

Il y en a trois, à choisir par un clic droit, *Personnage* :

- **Gabie**, la petite vigie du grand mât, dont les cheveux changent de couleur ;
- **Aurélie**, la méduse maître-nageuse, qui change de couleur tout entière ;
- **Mini Miku**, dont le voyant du casque change de couleur.

Vous pouvez aussi ajouter [vos propres modèles 3D](#personnages-en-3d). La taille se choisit au même endroit : *Taille*, de
50 à 300 %. Chaque personnage garde la sienne, car certains modèles sont plus petits que d'autres.

Elles font la sieste quand il ne se passe rien, s'agitent quand le PC travaille, transpirent quand ça chauffe, s'emmêlent quand
la place manque et paniquent quand c'est grave.

Si vous le lui demandez, elle peut aussi [régler les ventilateurs](#les-ventilateurs-facultatif).

## Installer

Téléchargez [**Vigie-setup.exe**](https://github.com/guyomen/my-3d-buddy-for-monitoring/releases/latest/download/Vigie-setup.exe)
(Windows 10 ou 11) et lancez-le ; pas besoin d'être administrateur. Il n'est pas signé : si Windows affiche un avertissement,
cliquez sur *Informations complémentaires*, puis *Exécuter quand même*. Il propose aussi d'installer
[LibreHardwareMonitor](#librehardwaremonitor), qui lit les capteurs : répondez oui, sauf si vous l'avez déjà.

Pour mettre à jour, installez la nouvelle version par-dessus. Vos réglages, vos modèles 3D et vos danses, dans `%APPDATA%\Vigie`, restent en
place, même après une désinstallation.

## Utiliser

- **Glisser** : la déplacer. Elle retient sa place.
- **Survoler** : sa bulle, avec les températures du moment. Sinon, elle ne parle que quand quelque chose change.
- **Cliquer** : les jauges et les courbes.
- **Caresser**, par quelques allers-retours de la souris sans cliquer : elle adore ça. Pendant sa sieste, ça la réveille.
- **Clic droit**, ou l'icône près de l'horloge : un minuteur, la cacher, la lancer avec Windows, les réglages, quitter…

Les clics à côté d'elle vont à la fenêtre du dessous.

## Ce qu'elle annonce

- **Un minuteur** : clic droit, *Minuteur*. Elle sonne même pendant un jeu en plein écran. La quitter oublie les minuteurs.
- **Le bilan d'une partie** : après au moins 10 minutes de jeu en plein écran, la durée et les températures les plus hautes.
- **Une nouvelle version** : elle le demande à GitHub une fois par jour, sans rien envoyer sur vous ni sur votre PC, et n'installe
  rien toute seule.
- **Une pause**, après le temps d'activité de votre choix. Éteint au départ.

Tout se règle, ou se coupe, dans *Réglages…*, *Annonces*.

### Avec du son

Elle fait « dring » quand un minuteur sonne, et joue quelques notes quand le PC a un problème. Ce qu'elle a à dire, elle le babille
aussi, avec une petite voix de jeu vidéo, différente pour chaque personnage ; un modèle 3D
remue la bouche en même temps, même voix coupée. Pendant un jeu en plein écran, seuls les minuteurs,
les messages du téléphone et les alertes sonnent encore. Les sons et la voix se coupent séparément, et le volume se règle, dans *Réglages…*, *Sons*.

### Depuis un autre programme

La vigie ouverte peut dire ce que vous voulez, jouer une action, ou lancer un minuteur. Si elle est fermée, il ne se passe rien.

```powershell
& "$env:LOCALAPPDATA\Vigie\vigie.exe" --action dire "La compilation est finie"
& "$env:LOCALAPPDATA\Vigie\vigie.exe" --minuteur 20 "les pâtes"
& "$env:LOCALAPPDATA\Vigie\vigie.exe" --action reprimander "Les tests ont échoué !"
```

Le texte est facultatif, sauf pour `dire`.

| Action | | Action | |
|---|---|---|---|
| `dire` | elle dit le texte, sans rien faire de spécial | `feter` | les poings en l'air, en sautant |
| `danser` | les poings en rythme | `reprimander` | le doigt accusateur |
| `disco` | un bras en l'air, puis l'autre | `bouder` | fâchée, elle regarde ailleurs |
| `sauter` | deux petits sauts de joie | `douter` | elle hausse les épaules |
| `tourner` | un tour sur elle-même | `reflechir` | la main au menton |
| `saluer` | coucou de la main | `etirer` | les bras bien hauts |
| `applaudir` | bravo ! | `paniquer` | elle agite les bras |
| `approuver` | le pouce levé | `courir` | elle court sur place |
| `chanter` | un micro à la main | `guetter` | une longue-vue à l'œil |
| `poireau` | elle le fait tournoyer | `lire` | elle lit son téléphone |
| `betise` | elle pousse ou réduit une fenêtre | | |

Les mouvements sont pour les modèles 3D ; un dessin dit seulement le texte. Si elle est en train de grimper, elle finit d'abord.
`betise` demande le mode *Aventure* ou *Chipie*, et une fenêtre pas trop grande où monter.

`--help` rappelle tout ça dans le terminal, et `--version` donne la version.

Par exemple, pour savoir quand [Claude Code](https://code.claude.com/docs) a fini, dans `%USERPROFILE%\.claude\settings.json` :

```json
{
  "hooks": {
    "Stop": [
      { "hooks": [{ "type": "command", "command": "\"$LOCALAPPDATA/Vigie/vigie.exe\" --action dire \"Claude a fini\"" }] }
    ]
  }
}
```

## Faire un audit

Clic droit, *Faire un audit…* : en quelques secondes, elle regarde les températures, la mémoire, les disques, les fichiers
temporaires, les programmes au démarrage et quelques réglages de Windows. Pour chaque point à revoir, elle dit pourquoi, quoi faire
et ce qu'on risque ; le bouton *Ouvrir*, quand il y en a un, mène au bon écran. Elle ne change et n'efface rien elle-même, et
l'audit reste sur le PC.

Une IA installée sur votre PC peut en plus l'expliquer avec des mots simples, si vous le voulez :

1. Installez [Ollama](https://ollama.com/), puis dans un terminal : `ollama pull qwen3.5:9b`, environ 6 Go à télécharger, pour
   une carte graphique de 8 Go. Pour une carte plus petite : `qwen3.5:4b`.
2. Clic droit, *Réglages…*, *IA* : choisissez le modèle.
3. Après un audit, cliquez sur *Expliquer avec l'IA*. Comptez environ 30 secondes, et quittez d'abord les jeux en plein écran.

Si Ollama est fermé, elle le lance, puis l'arrête une fois la réponse écrite. Ce que l'IA écrit est marqué comme tel et peut se
tromper ; les textes de la vigie restent affichés. Rien ne quitte le PC : les modèles « cloud » d'Ollama, qui passent par Internet,
ne sont pas proposés.

## Sur le téléphone

Une page web, pour un téléphone sur le même wifi : l'état du PC, et de quoi faire parler la vigie. Quelqu'un de la maison peut
ainsi laisser un message, et choisir le mouvement qui va avec. Éteint au départ.

1. Clic droit, *Téléphone…*, cochez *Ouvrir la vigie aux téléphones de la maison*. Si Windows demande une autorisation, acceptez-la.
2. Scannez le QR code avec le téléphone.
3. Dans le menu de son navigateur, *Ajouter à l'écran d'accueil*.

L'état du PC reste en haut. Dessous, deux onglets : *Discussion*, pour lui envoyer un message, et *Stats*, pour les jauges.

Sur le PC, la vigie fait « dring » et dit le message. Sa bulle propose quelques réponses, d'un clic ; pour en écrire une autre, ou
relire les messages, c'est dans *Téléphone…*. Un message passe même pendant un jeu en plein écran, sans le mouvement. Quitter la
vigie oublie la conversation.

- **La page ne s'ouvre pas** : dans les paramètres de Windows, *Réseau et Internet*, votre connexion doit être un *Réseau privé*.
  Puis, dans *Autoriser une application via le pare-feu*, cochez *Privé* pour la vigie.
- **Elle ne s'ouvre plus, un autre jour** : l'adresse du PC a pu changer. Scannez le nouveau code, ou réservez-lui une adresse dans
  votre box.
- Le QR code contient une clé : qui l'a peut lire les capteurs et faire parler la vigie, rien d'autre. *Changer le code* la retire à tout
  le monde. Les bêtises sont refusées, et les programmes ouverts ne sont pas montrés.
- Les échanges ne sont pas chiffrés : à n'utiliser que chez soi. La vigie ne répond qu'aux adresses d'un réseau privé.
- Pas de notification, et un modèle 3D y est remplacé par Gabie.
- Le port, 8765, se change dans `%APPDATA%\Vigie\telephone.json`, vigie fermée.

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

## Les ventilateurs (facultatif)

La vigie peut régler la vitesse des ventilateurs à la place du BIOS, par LibreHardwareMonitor. Clic droit, *Ventilateurs* :
*Silencieux*, *Normal* (les mêmes courbes, 8 °C plus tôt, sans arrêt) ou *Laisser faire le BIOS*, le choix de départ. Ces trois
choix restent gris tant qu'elle n'a aucun ventilateur à régler, et ne marchent qu'avec un LibreHardwareMonitor sur ce PC.

### Mes ventilateurs

Clic droit, *Ventilateurs*, *Mes ventilateurs…* : un schéma de votre boîtier, vu de côté (l'avant à droite), avec vos ventilateurs qui
tournent, leur vitesse, le sens de l'air et les températures. Les mêmes trois choix sont en haut. Une fois rempli, le schéma
s'affiche aussi sous le personnage dans *Voir les mesures*.

*Configurer*, puis cliquez sur un emplacement (haut, bas, arrière, avant, processeur, carte graphique) : combien de ventilateurs, dans
quel sens ils soufflent, et quelle commande les fait tourner. Plusieurs emplacements peuvent partager la même. Puis, pour chaque
commande, cochez *Vigie règle sa vitesse* et donnez son minimum. *Enregistrer* l'applique en quelques secondes. Sans cette coche, le schéma
ne fait que montrer. La carte graphique règle ses ventilateurs toute seule.

Pour savoir quelle commande fait tourner quoi, essayez-les une à une dans LibreHardwareMonitor (étape 1 plus bas).

**Le risque** : un mauvais réglage peut faire surchauffer le PC. Au moindre doute (capteurs perdus ou figés, ventilateur qui ne tourne
pas, vigie quittée, Windows qui s'éteint), elle rend la main au BIOS. Un second `vigie.exe`, sans fenêtre, le fait si la vigie
disparaît ; si les deux sont arrêtés de force en même temps (« Fin de tâche », installation d'une mise à jour), les ventilateurs
restent à leur dernière vitesse : quittez la vigie par son menu avant de mettre à jour. Si LibreHardwareMonitor plante pendant
qu'elle les règle, elle le relance. Une fois arrêté de force puis relancé, il ne sait plus rendre la main au BIOS jusqu'au
redémarrage du PC : la vigie continue alors de les régler, et vous le dit. La quitter à ce moment-là les laisse à fond.

Avant de fermer LibreHardwareMonitor vous-même, choisissez *Laisser faire le BIOS* et attendez quelques secondes : sinon, elle
prend cette fermeture pour une panne et le relance.

### Dans le fichier

La fenêtre écrit `%APPDATA%\Vigie\config.toml` pour vous, sans toucher à vos commentaires. Vous pouvez aussi le faire à la main (un
exemple est en commentaire à la fin d'un fichier neuf, et dans `vigie/config.toml.example`) :

1. Dans LibreHardwareMonitor, sous la carte mère, la partie *Controls* : clic droit sur une ligne, *Control*, essayez quelques
   valeurs et regardez la vitesse correspondante dans *Fans*, puis remettez *Default*.
2. L'identifiant (`commande`) est le `SensorId` de cette ligne dans `http://127.0.0.1:8085/data.json`, par exemple
   `/lpc/it8689e/0/control/0`.
3. Le `minimum` est la plus petite valeur où il tourne et repart à coup sûr après un arrêt, avec un peu de marge.
4. `genre` : `"processeur"` pour ceux du ventirad, `"boitier"` pour les autres. `arret = true` permet à un ventilateur du boîtier de
   s'arrêter quand il fait frais, après une minute et demie au calme.

Ensuite : clic droit, *Réglages…*, *Enregistrer*.

Les tables `[[emplacements]]` du même fichier ne servent qu'au schéma.

## Personnages en 3D

Clic droit, *Personnage*, *Ajouter un modèle 3D…* : choisissez un fichier `.vrm`, il apparaît aussitôt et reste dans le menu. Il
garde ses couleurs ; la température se lit à la lueur qui l'entoure. Il change de pose, s'étire, danse quand le PC travaille, et
suit la souris des yeux. Il a aussi de quoi s'occuper les mains : un micro pour chanter quand le PC travaille, une longue-vue quand les
capteurs sont introuvables, un téléphone pour lire vos messages. Et un poireau, si le modèle s'appelle Miku.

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

### Les danses

Un modèle 3D peut jouer les danses de MikuMikuDance (`.vmd`), avec leur musique. Clic droit, *Danse*, *Ajouter une danse…* :
choisissez le fichier `.vmd`, puis sa musique si vous l'avez (`.mp3`, `.wav`, `.ogg`, `.m4a` ou `.flac`). Il danse aussitôt, et la
danse reste dans le menu. Il danse sur place, suit les paroles avec la bouche si la danse les contient, et une tête accoudée se lève
pour l'occasion. Un jeu en plein écran ou un problème grave du PC arrête la musique.

Aucune danse n'est fournie ici. Où en trouver :

| | |
|---|---|
| [BowlRoll](https://bowlroll.net/) | Le site japonais où beaucoup d'auteurs déposent leurs danses |
| [Niconico](https://www.nicovideo.jp/tag/MMD%E3%83%A2%E3%83%BC%E3%82%B7%E3%83%A7%E3%83%B3%E9%85%8D%E5%B8%83%E3%81%82%E3%82%8A) | Les vidéos marquées « danse à télécharger » ; le lien est dans leur description |
| [DeviantArt](https://www.deviantart.com/tag/mmdmotion) et [Booth](https://booth.pm/en/search/MMD%20motion) | Gratuites ou payantes selon l'auteur |

- **La musique est rarement dans le pack**, à cause des droits d'auteur : le fichier « readme » dit en général de quelle chanson il
  s'agit. Si elle est dans le même dossier que la danse, la vigie la propose.
- **La musique est décalée ?** Votre version de la chanson ne commence pas au même moment. Pendant la danse : *Danse*, *Caler la
  musique*. C'est retenu pour chaque danse.
- **Un pack contient plusieurs `.vmd`** : l'un est la danse, les autres la caméra ou le visage. La vigie dit si ce n'est pas le bon.
- Les fichiers sont copiés dans `%APPDATA%\Vigie\danses`. La danse et sa musique y ont le même nom : pour ajouter la musique plus
  tard, déposez-la à côté.
- Le volume est celui de *Réglages…*, *Sons*. À zéro, il danse en silence.
- Chaque danse a ses conditions d'utilisation : lisez-les, surtout avant de publier une vidéo.

### Les modes

Clic droit, *Modèle 3D*. Les dessins, eux, restent où on les met.

- **Simple** : il reste où on le met.
- **Tête** : on ne voit que sa tête et ses épaules. Il s'accoude à la barre des tâches, une main qui pend devant, et ne joue que
  ses expressions. À la souris, il glisse le long de la barre, sans la quitter.
- **Sur fenêtre** : posez-le sur le bord d'une fenêtre, ou sur la barre des tâches. Il s'y assoit, et la suit quand elle bouge.
  Son dos et ses cheveux passent derrière, ses jambes pendent devant.
- **Suis-moi** : il marche vers la souris et s'arrête à côté.
- **Aventure** : il se promène, saute d'une fenêtre à l'autre, les escalade, et s'assoit quand l'envie lui prend.
- **Chipie** : l'aventure, plus une bêtise de temps en temps. Il réduit la fenêtre où il se tient, la secoue ou surfe dessus.

En *Suis-moi*, *Aventure* et *Chipie*, vous pouvez le lancer : lâchez-le en plein mouvement.
Contre un bord de l'écran, il rebondit… et proteste.

En *Aventure* et en *Chipie*, il ne bouge plus si la souris est sur lui ou si le PC a un problème. Dans tous les modes, il s'arrête
quand une application est en plein écran. Il ne monte pas sur une fenêtre agrandie : il n'y a pas de place au-dessus.

Une chipie ne ferme jamais rien : un clic suffit pour tout remettre. Elle attend que personne ne touche au clavier ni à la souris,
et ne recommence pas avant 2 minutes. Pour ne pas attendre : `--action betise`. Pour amuser quelqu'un avec, installez-la avec son accord : la vigie voit les programmes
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

Un seuil doit être dépassé 6 secondes de suite : les pointes sont ignorées. Les seuils se changent dans *Réglages…*, et servent
aussitôt. Le reste est dans `%APPDATA%\Vigie\config.toml`, que cette fenêtre peut ouvrir.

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

Clic droit, *Réglages…*, *LED* : allumez-la, donnez l'adresse du montage, et *Tester*.

| LED | Le PC |
|---|---|
| bleu, vert, jaune, rouge | de plus en plus chaud (paliers à 50, 60 et 70 °C avec les seuils d'origine) |
| mauve | attention, trop chaud ; clignotant : alerte |
| un éclair blanc toutes les 5 secondes | attention, mémoire ou disque presque plein ; blanc clignotant : alerte |
| cyan clignotant, quelques secondes | elle a [quelque chose à dire](#ce-quelle-annonce) |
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

L'application est dans `vigie/` : du Rust, et [Tauri](https://v2.tauri.app/) pour les fenêtres. Ses pages sont dans `pages/`.

- `capteurs.rs` lit LibreHardwareMonitor, `etat.rs` compare aux seuils et en déduit l'humeur, `phrases.rs` choisit ce qu'elle
  dit (des phrases écrites d'avance, sans IA), `moniteur.rs` répète tout ça toutes les 2 secondes.
- `audit.rs` juge le PC avec des règles, d'après ce que lit `inventaire.rs` et ce que la surveillance sait. Sa page : `audit.html`.
- `ia.rs` parle à Ollama, et contrôle ce qu'il écrit avant de le montrer.
- `fans.rs` règle les ventilateurs, et contient le gardien qui les rend au BIOS si la vigie disparaît.
- `led.rs` choisit la couleur de la LED et ne l'envoie que si elle change, ou pour la prolonger : la station l'éteint après
  10 secondes sans nouvelles.
- `annonces.rs` : la file de ce qu'elle a à dire ou à jouer, et `--action`. S'en servent `minuteur.rs`, `bilan.rs` (les
  parties) et `maj.rs` (les nouvelles versions). Ajouter une action : une ligne ici, et son mouvement dans `mouvements.js`.
- `telephone.rs` décide ce que le téléphone peut voir et demander, et `serveur.rs` est le petit serveur web qui le lui transmet. Ses
  pages : `mobile.html` sur le téléphone, `telephone.html` sur le PC. Une version de `cargo run` ne s'ouvre qu'à ce PC.
- `reglages.rs` écrit `config.toml` en gardant ses commentaires, puis chacun relit les réglages à son prochain tour.
- `memoire.rs` regroupe les processus de Windows par programme ou par projet.
- `fenetres.rs` crée les fenêtres et répond aux pages, `menu.rs` fait le menu et l'icône près de l'horloge, et `choix.rs`
  retient ce qu'on y choisit.
- `suivi.rs` suit la souris. La page envoie la silhouette du personnage ; 25 fois par seconde, on regarde si la souris est
  dessus pour rendre la fenêtre cliquable ou traversable. C'est aussi lui qui fait avancer la promenade.
- `promenade.rs` décide où va un modèle 3D, sans rien savoir de Windows : ses tests le font marcher des heures sur de faux
  bureaux. `monde.rs` décrit le bureau : où sont les fenêtres, et où l'on peut se tenir. `ecran.rs` lit les vraies fenêtres,
  et fait les bêtises.
- `js/compagnon.js` est la page du personnage flottant ; `js/bulle.js` et `js/silhouette.js` en sont deux morceaux.
- `js/personnage.js` anime le personnage choisi ; le reste ne lui parle que par `changer({ personnage, humeur, chaleur, … })`.
- `js/sons.js` calcule les sons et la voix : il n'y a aucun fichier audio.
- Pour ajouter un dessin : un fichier dans `js/personnages/`, une ligne dans `js/personnage.js` et une dans `choix.rs`.
- `js/modele/` affiche les modèles 3D, avec [three.js](https://threejs.org/) et [three-vrm](https://github.com/pixiv/three-vrm).
  Les mouvements sont écrits en code, dans `mouvements.js`, d'après les mesures du modèle. `modeles.rs` contrôle et range les fichiers.
- `js/danse.js` joue une danse et sa musique sur la même horloge, celle du son ; `js/modele/danses.js` lit le `.vmd` et l'adapte au modèle.
  `danses.rs` contrôle et range les fichiers.
- Pour essayer l'application à côté de celle qui tourne : `cargo run -- --essai dossier`, dans `vigie/`. Ses réglages vont dans ce
  dossier. Absent de la version publiée.
- Pour voir une humeur sans chauffer le PC : `python -m http.server 5070 --bind 127.0.0.1 -d pages` (ou un autre serveur de
  fichiers), puis `http://127.0.0.1:5070/?humeur=alerte` (`repos`, `tranquille`, `occupe`, `attention`, `attention-place`,
  `alerte`, `alerte-place`, `deconnecte`).
- `node vigie/icones.mjs` refait l'icône de l'application, une longue-vue.

## Tests

`cargo test` et `cargo clippy --all-targets`, dans `vigie/`. Pour les pages : `node --test vigie/pages.test.mjs`.

GitHub les relance à chaque envoi (`.github/workflows/ci.yml`). Pour publier une version : changez son numéro dans
`vigie/Cargo.toml`, lancez les tests (ils mettent à jour `Cargo.lock`), puis envoyez le tag,
`v1.2.3` par exemple. GitHub fabrique alors l'installateur, l'essaie et crée la release, avec le texte de
`.github/release.md`.

## Licence

Le projet est sous [licence MIT](LICENSE) : faites-en ce que vous voulez, sans garantie, mais gardez le nom de l'auteur et le texte
de la licence. Jusqu'à la version 1.1.0 comprise, il était dans le domaine public (Unlicense). Il a été écrit avec une IA (Claude).

Gabie et Aurélie sont des personnages originaux. three.js et three-vrm, dans `pages/vendor/`, gardent leur licence
(MIT), jointe à côté.

**Exception : Mini Miku**, un dessin de fan (`js/personnages/miku.js`), sans lien avec Crypton. *This software features an
adaptation of Hatsune Miku, © Crypton Future Media, Inc. 2007, licensed under a
[CC BY-NC](https://creativecommons.org/licenses/by-nc/3.0/).* Ce dessin est donc sous cette licence : pas d'usage commercial. Si
vous voulez vendre quelque chose à partir de ce projet, retirez-le.

L'application est gratuite : si on vous la vend, ou si vous la trouvez ailleurs que sur
[ce dépôt](https://github.com/guyomen/my-3d-buddy-for-monitoring), méfiez-vous.
