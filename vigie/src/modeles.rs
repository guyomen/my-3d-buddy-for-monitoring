//! Les modèles 3D ajoutés par l'utilisateur : un fichier .vrm par personnage, dans `%APPDATA%\Vigie\personnages`. Le nom du
//! fichier est celui du personnage : le renommer ou l'effacer suffit pour le changer ou le retirer.
use crate::commun::internet;
use base64::Engine;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OPENFILENAMEW,
};

const TAILLE_MAX: u64 = 200 << 20;
const IMAGE_MAX: u64 = 30 << 20;
const ABIME: &str = "Ce fichier est incomplet ou abîmé : téléchargez-le à nouveau.";

/// Ce que le modèle dit de lui-même.
#[derive(Debug, Default, PartialEq)]
pub struct Fiche {
    titre: String,
    auteur: String,
    licence: String,
    reserve: bool,
}

pub fn lister(dossier: &Path) -> Vec<String> {
    lister_par_genre(dossier, "vrm")
}

/// Les noms des fichiers de ce genre, dans l'ordre alphabétique.
pub fn lister_par_genre(dossier: &Path, genre: &str) -> Vec<String> {
    let fichiers = fs::read_dir(dossier).into_iter().flatten().flatten().map(|f| f.path());
    let mut noms: Vec<String> = fichiers
        .filter(|f| f.is_file() && f.extension().is_some_and(|e| e.eq_ignore_ascii_case(genre)))
        .filter_map(|f| f.file_stem()?.to_str().map(String::from))
        .collect();
    noms.sort_by_key(|nom| nom.to_lowercase());
    noms
}

/// Le nom vient d'une page : seulement un modèle de la liste, jamais un chemin.
pub fn lire(dossier: &Path, nom: &str) -> Result<Vec<u8>, String> {
    if !lister(dossier).iter().any(|n| n == nom) {
        return Err("ce modèle n'est plus dans le dossier".into());
    }
    let chemin = dossier.join(format!("{nom}.vrm"));
    let modele = ouvrir(&chemin)?; // il a pu être déposé là sans passer par le menu
    if !modele.adresses().is_empty() {
        return Err("il lui faut des images d'Internet, ajoutez-le par le menu".into());
    }
    fs::read(chemin).map_err(|e| e.to_string())
}

/// Contrôle et copie le fichier. S'il lui faut des images d'Internet, elles sont demandées à l'utilisateur, puis rangées dans la
/// copie : le modèle affiché ne va jamais sur Internet. Rend le nom du personnage et sa fiche, ou rien si c'est non.
pub fn importer(
    source: &Path,
    dossier: &Path,
    accord: impl Fn(&str) -> bool,
    telecharger: impl Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Option<(String, Fiche)>, String> {
    let mut modele = ouvrir(source)?;
    let adresses = modele.adresses();
    if !adresses.is_empty() {
        if !accord(&question(&adresses)) {
            return Ok(None);
        }
        for image in modele.json["images"].as_array_mut().into_iter().flatten().filter(|i| distante(i)) {
            let octets = telecharger(image["uri"].as_str().unwrap_or_default())?;
            let genre = genre_image(&octets).ok_or("Une des adresses du modèle ne donne pas une image.")?;
            let texte = base64::engine::general_purpose::STANDARD.encode(octets);
            image["uri"] = format!("data:{genre};base64,{texte}").into();
        }
    }
    let origine = source.file_stem().and_then(|n| n.to_str()).unwrap_or_default();
    let base = [modele.fiche.titre.as_str(), origine].into_iter().map(nom_de_fichier).find(|n| !n.is_empty());
    let nom = nom_libre(&base.unwrap_or_else(|| "Personnage".into()), &lister(dossier));
    let (arrivee, partiel) = (dossier.join(format!("{nom}.vrm")), dossier.join("copie.partiel"));
    fs::create_dir_all(dossier)
        .and_then(|()| {
            if adresses.is_empty() { fs::copy(source, &partiel).map(|_| ()) } else { modele.ecrire(source, &partiel) }
        })
        .and_then(|()| fs::rename(&partiel, arrivee))
        .map_err(|e| format!("La copie a échoué : {e}"))?;
    Ok(Some((nom, modele.fiche)))
}

fn question(adresses: &[String]) -> String {
    let mut sites: Vec<&str> = adresses.iter().filter_map(|a| a.split('/').nth(2)).collect();
    sites.sort_unstable();
    sites.dedup();
    format!(
        "Ce modèle a besoin d'images qui sont sur Internet ({} en tout), sur : {}.\n\n\
        Les télécharger ? Ce sera fait une seule fois. Sinon, le modèle n'est pas ajouté.",
        adresses.len(),
        sites.join(", ")
    )
}

/// En https seulement : une adresse en http pourrait viser un programme de ce PC, comme LibreHardwareMonitor.
pub fn telecharger(adresse: &str) -> Result<Vec<u8>, String> {
    let reponse = internet(Duration::from_secs(60)).get(adresse).call();
    let lu = reponse.and_then(|mut r| r.body_mut().with_config().limit(IMAGE_MAX).read_to_vec());
    lu.map_err(|e| format!("Une image n'a pas pu être téléchargée ({adresse}) : {e}"))
}

fn genre_image(octets: &[u8]) -> Option<&'static str> {
    match octets {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

fn distante(element: &Value) -> bool {
    element["uri"].as_str().is_some_and(|u| !u.starts_with("data:"))
}

/// « Nom », ou « Nom 2 » s'il est pris…
pub fn nom_libre(base: &str, pris: &[String]) -> String {
    let libre = |nom: &String| !pris.iter().any(|p| p.to_lowercase() == nom.to_lowercase());
    let noms = std::iter::once(base.to_string()).chain((2..).map(|i| format!("{base} {i}")));
    noms.into_iter().find(libre).unwrap_or_else(|| base.into())
}

/// Sans ce que Windows refuse dans un nom de fichier.
pub fn nom_de_fichier(texte: &str) -> String {
    let propre: String =
        texte.chars().map(|c| if c.is_control() || r#"<>:"/\|?*&"#.contains(c) { ' ' } else { c }).collect();
    let court: String = propre.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
    court.trim_matches(['.', ' ']).to_string()
}

/// Un .vrm est un glTF binaire : 12 octets d'en-tête, un bloc JSON, puis les données.
struct Modele {
    json: Value,
    fiche: Fiche,
    /// Où commencent les données dans le fichier.
    suite: u64,
}

impl Modele {
    fn adresses(&self) -> Vec<String> {
        let images = self.json["images"].as_array().into_iter().flatten();
        images.filter(|i| distante(i)).filter_map(|i| i["uri"].as_str().map(String::from)).collect()
    }

    /// Le même fichier, avec le JSON modifié.
    fn ecrire(&self, source: &Path, arrivee: &Path) -> std::io::Result<()> {
        let mut texte = self.json.to_string().into_bytes();
        texte.resize(texte.len().next_multiple_of(4), b' ');
        let (mut lu, mut ecrit) = (File::open(source)?, File::create(arrivee)?);
        let reste = lu.seek(SeekFrom::End(0))? - self.suite;
        lu.seek(SeekFrom::Start(self.suite))?;
        ecrit.write_all(b"glTF")?;
        for n in [2, 20 + texte.len() as u64 + reste, texte.len() as u64] {
            ecrit.write_all(&(n as u32).to_le_bytes())?;
        }
        ecrit.write_all(b"JSON")?;
        ecrit.write_all(&texte)?;
        std::io::copy(&mut lu, &mut ecrit).map(|_| ())
    }
}

fn ouvrir(chemin: &Path) -> Result<Modele, String> {
    let mut fichier = File::open(chemin).map_err(|e| e.to_string())?;
    let taille = fichier.metadata().map_err(|e| e.to_string())?.len();
    if taille > TAILLE_MAX {
        return Err("Ce fichier est trop lourd (200 Mo au plus).".into());
    }
    let mut debut = [0; 20];
    if fichier.read_exact(&mut debut).is_err() || &debut[..4] != b"glTF" {
        return Err("Ce n'est pas un fichier .vrm. S'il vient d'une archive .zip, il faut d'abord l'extraire.".into());
    }
    let nombre = |i: usize| u32::from_le_bytes([debut[i], debut[i + 1], debut[i + 2], debut[i + 3]]) as u64;
    let (version, total, longueur) = (nombre(4), nombre(8), nombre(12));
    if version != 2 || &debut[16..] != b"JSON" || total > taille || longueur > taille - 20 {
        return Err(ABIME.into());
    }
    let mut texte = vec![0; longueur as usize];
    fichier.read_exact(&mut texte).map_err(|_| ABIME)?;
    let json = serde_json::from_slice(&texte).map_err(|_| ABIME)?;
    let modele = Modele { fiche: decrire(&json)?, json, suite: 20 + longueur };
    let tout_https = modele.adresses().iter().all(|a| a.starts_with("https://"));
    if !tout_https || modele.json["buffers"].as_array().is_some_and(|l| l.iter().any(distante)) {
        return Err("Ce modèle dépend d'autres fichiers : il en faut un complet, en un seul .vrm.".into());
    }
    Ok(modele)
}

fn decrire(modele: &Value) -> Result<Fiche, String> {
    let (ancien, nouveau) = (&modele["extensions"]["VRM"]["meta"], &modele["extensions"]["VRMC_vrm"]["meta"]);
    if !ancien.is_object() && !nouveau.is_object() {
        return Err("Ce modèle 3D n'est pas un personnage VRM : il n'a ni squelette ni visage reconnus.".into());
    }
    let texte = |v: &Value| v.as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    let premier = |v: [&Value; 2]| v.into_iter().map(texte).find(|t| !t.is_empty()).unwrap_or_default();
    Ok(if nouveau.is_object() {
        let auteurs = nouveau["authors"].as_array().map(|l| l.iter().map(texte).collect::<Vec<_>>().join(", "));
        Fiche {
            titre: texte(&nouveau["name"]),
            auteur: auteurs.unwrap_or_default(),
            licence: premier([&nouveau["otherLicenseUrl"], &nouveau["licenseUrl"]]),
            reserve: matches!(
                nouveau["avatarPermission"].as_str(),
                None | Some("onlyAuthor" | "onlySeparatelyLicensedPerson")
            ),
        }
    } else {
        Fiche {
            titre: texte(&ancien["title"]),
            auteur: texte(&ancien["author"]),
            licence: premier([&ancien["otherLicenseUrl"], &ancien["licenseName"]])
                .replace("Redistribution_Prohibited", "redistribution interdite"),
            reserve: matches!(ancien["allowedUserName"].as_str(), Some("OnlyAuthor" | "ExplicitlyLicensedPerson")),
        }
    })
}

impl Fiche {
    pub fn resume(&self, nom: &str) -> String {
        let ou = |t: &str| if t.is_empty() { "non indiqué".to_string() } else { t.chars().take(300).collect() };
        let mut texte = format!("{nom} arrive !\n\nAuteur : {}\nLicence : {}", ou(&self.auteur), ou(&self.licence));
        if self.reserve {
            texte += "\n\nAttention : d'après le fichier, ce modèle est réservé à son auteur ou aux personnes qu'il autorise.";
        }
        texte
    }
}

/// Le titre de la fenêtre « Ouvrir », le nom de ce qu'on y cherche, et les fichiers montrés.
pub const PERSONNAGE: [&str; 3] = ["Choisir un personnage 3D (.vrm)", "Personnages 3D (*.vrm)", "*.vrm"];
pub const DANSE: [&str; 3] = ["Choisir une danse (.vmd)", "Danses de MikuMikuDance (*.vmd)", "*.vmd"];
pub const MUSIQUE: [&str; 3] =
    ["Choisir la musique de cette danse", "Musiques (*.mp3, *.wav…)", "*.mp3;*.wav;*.ogg;*.m4a;*.flac"];

/// La fenêtre « Ouvrir » de Windows. Bloque jusqu'au choix : à appeler dans un fil à part.
pub fn choisir_fichier([titre, nom, fichiers]: [&str; 3]) -> Option<PathBuf> {
    let en_large = |texte: String| texte.encode_utf16().collect::<Vec<u16>>();
    let (titre, filtre) = (en_large(format!("{titre}\0")), en_large(format!("{nom}\0{fichiers}\0\0")));
    let mut chemin = [0u16; 2048];
    // SAFETY : une structure de nombres et de pointeurs, où zéro veut dire « rien »
    let mut demande: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    demande.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    demande.lpstrFilter = filtre.as_ptr();
    demande.lpstrTitle = titre.as_ptr();
    demande.lpstrFile = chemin.as_mut_ptr();
    demande.nMaxFile = chemin.len() as u32;
    demande.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
    // SAFETY : les textes, terminés par zéro, et `chemin` vivent plus longtemps que l'appel
    let choisi = unsafe { GetOpenFileNameW(&mut demande) } != 0;
    let fin = chemin.iter().position(|c| *c == 0)?;
    choisi.then(|| PathBuf::from(String::from_utf16_lossy(&chemin[..fin])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn glb(json: &Value) -> Vec<u8> {
        let texte = json.to_string().into_bytes();
        let mut octets = b"glTF".to_vec();
        for n in [2, 20 + texte.len() as u32, texte.len() as u32] {
            octets.extend(n.to_le_bytes());
        }
        [octets, b"JSON".to_vec(), texte].concat()
    }

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vigie-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn import_et_lecture() {
        let d = dossier("import");
        let (source, arrivee) = (d.join("123.vrm"), d.join("personnages"));
        let meta =
            json!({"title": " Fée:  <verte> ", "author": "Moi", "allowedUserName": "OnlyAuthor", "licenseName": "CC0"});
        fs::write(&source, glb(&json!({"extensions": {"VRM": {"meta": meta}}}))).unwrap();
        let importe = || importer(&source, &arrivee, |_| panic!(), |_| panic!()).unwrap().unwrap();
        let (nom, fiche) = importe();
        assert_eq!((nom.as_str(), fiche.reserve), ("Fée verte", true));
        assert!(fiche.resume(&nom).contains("Licence : CC0"));
        assert_eq!(importe().0, "Fée verte 2");
        assert_eq!(lister(&arrivee), ["Fée verte", "Fée verte 2"]);
        assert_eq!(lire(&arrivee, "Fée verte").unwrap(), fs::read(&source).unwrap());
        assert!(lire(&arrivee, "../123").is_err());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn images_d_internet() {
        let d = dossier("images");
        let (source, arrivee) = (d.join("fée.vrm"), d.join("personnages"));
        let images =
            json!([{"uri": "https://exemple.fr/a.png"}, {"uri": "https://exemple.fr/b.png"}, {"bufferView": 0}]);
        let suite = b"\x04\0\0\0BIN\0abcd";
        let mut octets = glb(&json!({"extensions": {"VRM": {"meta": {}}}, "images": images}));
        octets.extend(suite);
        fs::write(&source, &octets).unwrap();
        let png = |_: &str| Ok(b"\x89PNG...".to_vec());

        assert_eq!(importer(&source, &arrivee, |_| false, |_| panic!()), Ok(None));
        assert!(
            importer(&source, &arrivee, |_| true, |_| Ok(b"<html>".to_vec())).unwrap_err().contains("pas une image")
        );
        assert!(lister(&arrivee).is_empty());

        let accord = |q: &str| q.contains("(2 en tout), sur : exemple.fr.");
        let (nom, _) = importer(&source, &arrivee, accord, png).unwrap().unwrap();
        let copie = lire(&arrivee, &nom).unwrap();
        assert!(copie.ends_with(suite) && copie.len() as u32 == u32::from_le_bytes(copie[8..12].try_into().unwrap()));
        let modele = ouvrir(&arrivee.join(format!("{nom}.vrm"))).unwrap();
        assert_eq!(modele.json["images"][1]["uri"], "data:image/png;base64,iVBORy4uLg==");

        fs::write(arrivee.join("déposé.vrm"), octets).unwrap();
        assert!(lire(&arrivee, "déposé").unwrap_err().contains("par le menu"));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn modele_vrm_1() {
        let meta = json!({"name": "Lune", "authors": ["A", "B"], "licenseUrl": "https://vrm.dev/licenses/1.0/", "avatarPermission": "everyone"});
        let fiche = decrire(&json!({"extensions": {"VRMC_vrm": {"meta": meta}}})).unwrap();
        assert_eq!((fiche.auteur.as_str(), fiche.reserve), ("A, B", false));
        assert_eq!(fiche.licence, "https://vrm.dev/licenses/1.0/");
    }

    #[test]
    fn fichiers_refuses() {
        let d = dossier("refus");
        let vrm = json!({"extensions": {"VRM": {"meta": {}}}, "images": [{"uri": "http://127.0.0.1:8085/a.png"}]});
        let coupe = glb(&vrm)[..60].to_vec();
        for (octets, attendu) in [
            (b"PK\x03\x04".to_vec(), ".zip"),
            (coupe, "abîmé"),
            (glb(&json!({"asset": {}})), "pas un personnage"),
            (glb(&vrm), "d'autres fichiers"),
        ] {
            let f = d.join("essai.vrm");
            fs::write(&f, octets).unwrap();
            assert!(ouvrir(&f).err().unwrap().contains(attendu), "{attendu}");
        }
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn noms_de_fichiers() {
        for (texte, attendu) in [("a/b\\c", "a b c"), ("..", ""), ("  ", ""), ("ミク", "ミク"), ("fin. ", "fin")] {
            assert_eq!(nom_de_fichier(texte), attendu);
        }
    }
}
