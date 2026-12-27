# Vigie

Mini Miku, un petit chibi en pixel art, flotte sur le bureau et surveille le PC : températures, charge, mémoire, disque.
Elle fait la sieste quand il ne se passe rien, agite son poireau quand le PC travaille, transpire quand ça chauffe et
panique quand c'est grave.

## Lancer

Double-cliquez sur `Vigie.exe` (s'il n'existe pas encore : `compiler.bat`, voir plus bas).

- **Glisser** : la déplacer. Elle retient sa place.
- **Survoler** : sa bulle, avec les températures du moment. Sinon, elle ne parle que quand quelque chose change.
- **Cliquer** : les jauges et les courbes.
- **Clic droit**, ou l'icône près de l'horloge : la cacher, la lancer avec Windows, les réglages, quitter.

Les clics à côté d'elle vont à la fenêtre du dessous.

Il faut [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor), lancé **en administrateur**,
avec *Options > Remote Web Server > Run*. C'est lui qui lit les capteurs ; la vigie le lit sur
`http://127.0.0.1:8085/data.json` et n'a besoin d'aucun droit.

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

Un seuil doit être dépassé 6 secondes de suite : les pointes sont ignorées. Les réglages, dont la taille du personnage, sont
dans `%APPDATA%\Vigie\config.toml` (menu *Réglages…*) ; relancez la vigie après une modification.

## Compiler

`compiler.bat` fabrique `Vigie.exe`. Il faut, une seule fois :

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
- `memoire.rs` regroupe les processus de Windows par programme ou par projet.
- `fenetres.rs` : la fenêtre flottante, le menu, et la souris. La page envoie la silhouette du personnage ; 25 fois par
  seconde, on regarde si la souris est dessus pour rendre la fenêtre cliquable ou traversable.
- Les pages sont dans `src/vigie/static/`, partagées avec la version web. `js/personnage.js` dessine Miku ; le reste ne lui
  parle que par `changer({ humeur, nom, cause, energie })` : un personnage 3D pourra la remplacer avec la même fonction.
- `node bureau/icones.mjs` refait l'icône à partir du dessin.

## Version web (Python)

La première version, dans le navigateur : `lancer.bat`, puis http://127.0.0.1:5070. Mêmes jauges, sans la liste des programmes ; réglages dans `config.toml`.
Elle sert aussi à voir une humeur sans chauffer le PC : `http://127.0.0.1:5070/?humeur=alerte` (`repos`, `tranquille`,
`occupe`, `attention`, `attention-place`, `alerte`, `alerte-place`, `deconnecte`).

## Tests

- `cargo test` et `cargo clippy --all-targets`, dans `bureau/`
- `uv run --extra dev pytest` et `uv run --extra dev ruff check .`

## Licence

Le code est dans le domaine public ([Unlicense](LICENSE)) : faites-en ce que vous voulez, sans garantie. Il a été écrit avec
une IA (Claude).

Hatsune Miku appartient à Crypton Future Media. Le personnage est un dessin de fan, sans lien avec eux, et la licence ne
couvre que le code. L'application est gratuite : si on vous la vend, ou si vous la trouvez ailleurs que sur
[ce dépôt](https://github.com/guyomen/my-3d-buddy-for-monitoring), méfiez-vous.
