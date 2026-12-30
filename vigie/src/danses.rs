//! Les danses de MikuMikuDance ajoutées par l'utilisateur, dans `%APPDATA%\Vigie\danses` : un fichier .vmd par danse, et sa musique
//! à côté, sous le même nom. La page les joue ensemble, voir js/danse.js ; ici, on les range et on retient celle qui se joue.
use crate::commun::ouvrir;
use crate::{annonces, modeles};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const TAILLE_MAX: u64 = 150 << 20; // un .wav d'un quart d'heure
const MUSIQUES: [&str; 5] = ["mp3", "wav", "ogg", "m4a", "flac"];
const ENTETE: &[u8] = b"Vocaloid Motion Data";
const CLE: usize = 111; // octets par position clé d'un os
const IMAGES: u32 = 30; // par seconde

/// La danse demandée au personnage.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Danse {
    /// Redemander la même la recommence.
    pub numero: u32,
    pub nom: String,
}

#[derive(Default)]
struct Scene {
    numero: u32,
    danse: Option<Danse>,
    /// Il s'arrête de marcher ou de grimper : la page ne sait encore rien.
    prepare: bool,
    /// La dernière jouée : c'est elle qu'on cale sur sa musique.
    derniere: Option<String>,
}

static SCENE: Mutex<Scene> = Mutex::new(Scene { numero: 0, danse: None, prepare: false, derniere: None });

/// Attend que le personnage soit debout, puis le dit à la page, qui lit l'état chaque seconde.
pub fn jouer(nom: &str) {
    let danse = {
        let mut scene = ouvrir(&SCENE);
        scene.numero += 1;
        (scene.prepare, scene.danse, scene.derniere) = (true, None, Some(nom.into()));
        Danse { numero: scene.numero, nom: nom.into() }
    };
    std::thread::spawn(move || {
        annonces::attendre_qu_elle_soit_prete();
        let mut scene = ouvrir(&SCENE);
        if scene.prepare && scene.numero == danse.numero {
            (scene.prepare, scene.danse) = (false, Some(danse));
        }
    });
}

pub fn arreter() {
    let mut scene = ouvrir(&SCENE);
    (scene.prepare, scene.danse) = (false, None);
}

/// La page l'a finie, ou n'a pas pu la jouer. Une autre a pu être demandée entre-temps.
pub fn finie(numero: u32) {
    let mut scene = ouvrir(&SCENE);
    if scene.danse.as_ref().is_some_and(|d| d.numero == numero) {
        scene.danse = None;
    }
}

pub fn actuelle() -> Option<Danse> {
    ouvrir(&SCENE).danse.clone()
}

pub fn derniere() -> Option<String> {
    ouvrir(&SCENE).derniere.clone()
}

/// La promenade s'arrête le temps de la danse.
pub fn en_cours() -> bool {
    let scene = ouvrir(&SCENE);
    scene.prepare || scene.danse.is_some()
}

// ---------------------------------------------------------------- les fichiers

fn genre(fichier: &Path) -> String {
    fichier.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase()
}

fn est_une_musique(fichier: &Path) -> bool {
    MUSIQUES.contains(&genre(fichier).as_str())
}

pub fn lister(dossier: &Path) -> Vec<String> {
    modeles::lister_par_genre(dossier, "vmd")
}

/// Le nom vient d'une page : seulement une danse de la liste, jamais un chemin.
pub fn lire(dossier: &Path, nom: &str) -> Result<Vec<u8>, String> {
    if !lister(dossier).iter().any(|n| n == nom) {
        return Err("cette danse n'est plus dans le dossier".into());
    }
    lire_fichier(&dossier.join(format!("{nom}.vmd")))
}

/// Vide si la danse est muette.
pub fn lire_musique(dossier: &Path, nom: &str) -> Result<Vec<u8>, String> {
    if !lister(dossier).iter().any(|n| n == nom) {
        return Ok(Vec::new());
    }
    let musique = MUSIQUES.iter().map(|genre| dossier.join(format!("{nom}.{genre}"))).find(|f| f.is_file());
    musique.map_or(Ok(Vec::new()), |f| lire_fichier(&f))
}

fn lire_fichier(chemin: &Path) -> Result<Vec<u8>, String> {
    let taille = fs::metadata(chemin).map_err(|e| e.to_string())?.len();
    if taille > TAILLE_MAX {
        return Err("Ce fichier est trop lourd (150 Mo au plus).".into());
    }
    fs::read(chemin).map_err(|e| e.to_string())
}

/// Un .vmd peut aussi ne contenir que la caméra, les lumières ou le visage : un pack en a souvent plusieurs.
pub fn controler(source: &Path) -> Result<(), String> {
    let octets = lire_fichier(source)?;
    if !octets.starts_with(ENTETE) {
        return Err("Ce n'est pas une danse .vmd. Si elle vient d'une archive .zip, il faut d'abord l'extraire.".into());
    }
    let debut = if octets[..octets.len().min(30)].windows(4).any(|m| m == b"0002") { 50 } else { 40 };
    let nombre = |i: usize| octets.get(i..i + 4).map(|o| u32::from_le_bytes([o[0], o[1], o[2], o[3]]));
    let cles = nombre(debut).unwrap_or(0) as usize;
    let abime = "Ce fichier est incomplet ou abîmé : téléchargez-le à nouveau.";
    let suite = cles.checked_mul(CLE).and_then(|n| octets.get(debut + 4..)?.get(..n)).ok_or(abime)?;
    let fin = suite.chunks(CLE).map(|c| u32::from_le_bytes([c[15], c[16], c[17], c[18]])).max().unwrap_or(0);
    if fin < IMAGES {
        return Err(
            "Il n'y a pas de danse dans ce fichier : c'est sans doute la caméra, le visage ou une simple pose. \
            Essayez un autre .vmd du même dossier."
                .into(),
        );
    }
    Ok(())
}

/// La musique rangée avec la danse : sous le même nom, ou la seule du dossier.
pub fn musique_voisine(source: &Path) -> Option<PathBuf> {
    let fichiers = fs::read_dir(source.parent()?).ok()?.flatten().map(|f| f.path());
    let mut musiques: Vec<PathBuf> = fichiers.filter(|f| f.is_file() && est_une_musique(f)).collect();
    if let Some(place) = musiques.iter().position(|f| f.file_stem() == source.file_stem()) {
        return Some(musiques.swap_remove(place));
    }
    if musiques.len() == 1 { musiques.pop() } else { None }
}

/// Copie la danse et sa musique, et rend son nom.
pub fn importer(source: &Path, musique: Option<&Path>, dossier: &Path) -> Result<String, String> {
    controler(source)?;
    if let Some(musique) = musique {
        if !est_une_musique(musique) {
            return Err(format!("Il faut une musique en .{}.", MUSIQUES.join(", .")));
        }
        if fs::metadata(musique).map_err(|e| e.to_string())?.len() > TAILLE_MAX {
            return Err("Cette musique est trop lourde (150 Mo au plus).".into());
        }
    }
    let base = modeles::nom_de_fichier(source.file_stem().and_then(|n| n.to_str()).unwrap_or_default());
    let nom = modeles::nom_libre(if base.is_empty() { "Danse" } else { &base }, &lister(dossier));
    let copier = || -> std::io::Result<()> {
        fs::create_dir_all(dossier)?;
        // Une musique restée d'une danse effacée jouerait à la place de la bonne
        for genre in MUSIQUES {
            let reste = dossier.join(format!("{nom}.{genre}"));
            if reste.is_file() {
                fs::rename(&reste, dossier.join(format!("{nom} (ancienne).{genre}")))?;
            }
        }
        if let Some(musique) = musique {
            fs::copy(musique, dossier.join(format!("{nom}.{}", genre(musique))))?;
        }
        fs::copy(source, dossier.join(format!("{nom}.vmd"))).map(|_| ())
    };
    copier().map_err(|e| format!("La copie a échoué : {e}"))?;
    Ok(nom)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vmd(images: &[u32]) -> Vec<u8> {
        let mut octets = b"Vocaloid Motion Data 0002".to_vec();
        octets.resize(50, 0);
        octets.extend((images.len() as u32).to_le_bytes());
        for image in images {
            let mut cle = [0; CLE];
            cle[15..19].copy_from_slice(&image.to_le_bytes());
            octets.extend(cle);
        }
        octets
    }

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vigie-danses-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn une_danse_et_sa_musique() {
        let d = dossier("import");
        let (source, arrivee) = (d.join("Valse.vmd"), d.join("danses"));
        fs::write(&source, vmd(&[0, 900])).unwrap();
        assert_eq!(musique_voisine(&source), None);
        fs::write(d.join("chanson.MP3"), "la la").unwrap();
        assert_eq!(musique_voisine(&source), Some(d.join("chanson.MP3")));
        fs::write(d.join("autre.wav"), "do ré").unwrap();
        assert_eq!(musique_voisine(&source), None); // laquelle ?
        fs::write(d.join("Valse.ogg"), "mi fa").unwrap();
        assert_eq!(musique_voisine(&source), Some(d.join("Valse.ogg")));

        let nom = importer(&source, Some(&d.join("chanson.MP3")), &arrivee).unwrap();
        assert_eq!((nom.as_str(), lire_musique(&arrivee, &nom).unwrap()), ("Valse", b"la la".to_vec()));
        assert_eq!(importer(&source, None, &arrivee).unwrap(), "Valse 2");
        assert!(lire_musique(&arrivee, "Valse 2").unwrap().is_empty());
        assert_eq!(lister(&arrivee), ["Valse", "Valse 2"]);
        assert_eq!(lire(&arrivee, "Valse").unwrap(), fs::read(&source).unwrap());
        assert!(lire(&arrivee, "../Valse").is_err() && lire_musique(&arrivee, "../Valse").unwrap().is_empty());
        assert!(importer(&source, Some(&source), &arrivee).unwrap_err().contains(".mp3"));

        // Effacée, puis remise sans musique : l'ancienne ne revient pas
        fs::remove_file(arrivee.join("Valse.vmd")).unwrap();
        assert_eq!(importer(&source, None, &arrivee).unwrap(), "Valse");
        assert!(lire_musique(&arrivee, "Valse").unwrap().is_empty());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn fichiers_refuses() {
        let d = dossier("refus");
        let coupe = vmd(&[0, 900])[..200].to_vec();
        for (octets, attendu) in [
            (b"PK\x03\x04".to_vec(), ".zip"),
            (coupe, "abîmé"),
            (ENTETE.to_vec(), "abîmé"),
            (vmd(&[]), "caméra"),
            (vmd(&[0]), "pose"),
        ] {
            let f = d.join("essai.vmd");
            fs::write(&f, octets).unwrap();
            assert!(controler(&f).unwrap_err().contains(attendu), "{attendu}");
        }
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn une_danse_a_la_fois() {
        assert!(!en_cours());
        jouer("A");
        assert!(en_cours());
        jouer("B");
        while actuelle().is_none() {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::thread::sleep(std::time::Duration::from_millis(400)); // la première, dépassée, ne prend pas sa place
        let b = actuelle().unwrap();
        assert_eq!((b.nom.as_str(), derniere().as_deref()), ("B", Some("B")));
        finie(b.numero - 1);
        assert!(en_cours());
        finie(b.numero);
        assert!(!en_cours() && actuelle().is_none() && derniere().is_some());
        jouer("C");
        arreter();
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert!(!en_cours());
    }
}
