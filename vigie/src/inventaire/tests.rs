use super::*;
use crate::audit::{examiner, resume, tests::releves};
use std::fs;

/// Une structure SMBIOS : son genre, son corps (après les 4 octets d'en-tête) et ses textes.
fn structure(genre: u8, corps: &[u8], textes: &[&str]) -> Vec<u8> {
    let mut s = vec![genre, (corps.len() + 4) as u8, 0, 0];
    s.extend_from_slice(corps);
    for t in textes {
        s.extend_from_slice(t.as_bytes());
        s.push(0);
    }
    if textes.is_empty() {
        s.push(0);
    }
    s.push(0);
    s
}

/// Un emplacement de mémoire (genre 17), de `longueur` octets.
fn emplacement(longueur: usize, taille: u16, reglee: u16, textes: &[&str]) -> Vec<u8> {
    let mut s = vec![0u8; longueur];
    let mut ecrire = |i: usize, octets: &[u8]| {
        if let Some(place) = s.get_mut(i..i + octets.len()) {
            place.copy_from_slice(octets);
        }
    };
    ecrire(0x0C, &taille.to_le_bytes());
    ecrire(0x12, &[26]);
    ecrire(0x15, &2133u16.to_le_bytes());
    ecrire(0x1A, &[2]);
    ecrire(0x20, &reglee.to_le_bytes());
    structure(17, &s[4..], textes)
}

fn table(structures: &[Vec<u8>]) -> Vec<u8> {
    let mut t = vec![0; 8];
    structures.iter().for_each(|s| t.extend_from_slice(s));
    t
}

fn resumer(liste: &[Barrette]) -> Vec<(u8, u16, &str)> {
    liste.iter().map(|b| (b.genre, b.reglee, b.reference.as_str())).collect()
}

#[test]
fn une_table_smbios() {
    let t = table(&[
        structure(0, &[1, 2], &["Fabricant", "1.0"]),
        emplacement(0x28, 8192, 3200, &["Marque", "REF3200C16   "]),
        emplacement(0x28, 0, 0, &[]), // vide
        structure(32, &[0; 6], &[]),
        emplacement(0x22, 8192, 2400, &["Marque", "AUTRE"]),
        emplacement(0x21, 8192, 2400, &["Marque"]), // trop courte pour la vitesse, et le texte 2 manque
        structure(127, &[], &[]),
        emplacement(0x28, 8192, 3200, &["Marque", "APRES LA FIN"]),
    ]);
    assert_eq!(resumer(&barrettes(&t)), [(26, 3200, "REF3200C16"), (26, 2400, "AUTRE"), (26, 0, "")]);
}

#[test]
fn une_table_coupee_ou_abimee() {
    let t = table(&[emplacement(0x28, 8192, 3200, &["M", "R"]), emplacement(0x28, 8192, 3200, &["M", "R"])]);
    // Coupée n'importe où : jamais de plantage, et jamais plus que ce qui est entier
    for n in 0..=t.len() {
        assert!(barrettes(&t[..n]).len() <= 2);
    }
    assert_eq!(barrettes(&t[..t.len() - 1]).len(), 1);
    for longueur in 0..4 {
        assert!(barrettes(&table(&[vec![17, longueur, 0, 0, 0, 0]])).is_empty());
    }
    assert!(barrettes(&table(&[vec![17, 200, 0, 0, 1, 0, 0]])).is_empty()); // plus longue que la table
    assert!(barrettes(&table(&[structure(17, &[1; 4], &[])])).is_empty()); // trop courte pour une barrette
    // Des octets quelconques
    for graine in 0..200u32 {
        let t: Vec<u8> = (0..300u32).map(|i| (i.wrapping_mul(graine * 31 + 7) >> 3) as u8).collect();
        barrettes(&t);
    }
}

#[test]
fn les_dates_de_pilote() {
    let aujourd_hui = jour(2026, 12, 30);
    assert_eq!(jour(1970, 1, 1), 0);
    assert_eq!(jour(2000, 3, 1), 11_017);
    assert_eq!(age("12-10-2026", aujourd_hui), Some(20));
    assert_eq!(age("1-5-2026", aujourd_hui), Some(359));
    assert_eq!(age("01-05-2026", aujourd_hui), Some(359));
    assert_eq!(age("12-30-2025", aujourd_hui), Some(365));
    assert_eq!(age("2-29-2024", jour(2024, 3, 1)), Some(1));
    assert_eq!(age("1-1-2027", aujourd_hui), Some(0));
    for fausse in
        ["", "13-1-2026", "0-1-2026", "2-29-2026", "4-31-2026", "1-0-2026", "2026-12-10", "12/10/2026", "a-b-c"]
    {
        assert_eq!(age(fausse, aujourd_hui), None, "{fausse}");
    }
}

#[test]
fn le_mode_econome() {
    use Economie::{Mode, Non, Plan};
    assert_eq!(economie(ECONOMIE, None, false), Plan);
    assert_eq!(economie(&ECONOMIE.to_uppercase(), Some(ECONOMIE_EN_PLUS), true), Plan);
    assert_eq!(economie(NORMALE, Some(ECONOMIE_EN_PLUS), false), Mode);
    assert_eq!(economie("autre", None, true), Mode);
    assert_eq!(economie("autre", None, false), Non);
    // Haute performance, performances optimales… : un vieux réglage n'y compte plus
    assert_eq!(economie("autre", Some(ECONOMIE_EN_PLUS), false), Non);
    assert_eq!(economie(NORMALE, Some("00000000-0000-0000-0000-000000000000"), false), Non);
}

#[test]
fn la_batterie() {
    assert!([0, 1, 2, 4, 8, 9].into_iter().all(batterie));
    assert!(!batterie(128) && !batterie(255));
}

#[test]
fn les_modes_d_ecran_d_une_autre_definition() {
    let modes = [(1920, 1080, 75), (1280, 720, 240), (1920, 1200, 165), (1920, 1080, 60)];
    assert_eq!(frequence_max((1920, 1080, 60), modes.into_iter()), 75);
    assert_eq!(frequence_max((800, 600, 60), modes.into_iter()), 60);
}

#[test]
fn le_choix_de_la_carte() {
    let carte = |nom: &str, memoire, cle: &str| (nom.to_string(), memoire, cle.to_string());
    let cartes = [carte("Retirée", 16, "0000"), carte("Intégrée", 0, "0001"), carte("Dédiée", 8, "0002")];
    let choisir = |presentes: &[&str]| {
        let presentes: Vec<_> = presentes.iter().map(|p| p.to_string()).collect();
        choisir_carte(cartes.clone().into_iter(), &presentes).map(|c| c.1)
    };
    assert_eq!(choisir(&["Intégrée", "Dédiée", "Dédiée"]).unwrap(), "0002");
    assert_eq!(choisir(&["Intégrée"]).unwrap(), "0001");
    assert_eq!(choisir(&["Inconnue"]), None);
    assert!(est_une_carte("PCI\\VEN_1002&DEV_73FF") && est_une_carte("pci\\ven_8086"));
    assert!(est_une_carte("ACPI\\VEN_QCOM&DEV_0C36"));
    assert!(!est_une_carte("Root\\EcranVirtuel") && !est_une_carte(""));
}

#[test]
fn les_applications_du_store() {
    let taches = [
        ("Editeur.Active_abc".to_string(), vec![0, 2]),
        ("Editeur.Imposee_abc".to_string(), vec![4]),
        ("Editeur.Coupee_abc".to_string(), vec![0, 1, 3]),
        ("Editeur.Partie_abc".to_string(), vec![2]),
    ];
    let paquets = [
        "Editeur.Active_1.0_x64__abc",
        "Editeur.Active_1.0_neutral_split.language-fr_abc",
        "Editeur.Imposee_2.0_x64__abc",
        "Editeur.Coupee_1.0_x64__abc",
        "Editeur.Partie_1.0_x64__autre",
        "Editeur.PartieAussi_1.0_x64__abc",
    ]
    .map(String::from);
    let nom = |p: &str| match p {
        "Editeur.Active_1.0_x64__abc" => Some("ms-resource:Nom".into()),
        "Editeur.Active_1.0_neutral_split.language-fr_abc" => Some("Mon appli".into()),
        _ => Some("@{ressource}".into()),
    };
    assert_eq!(applications(&taches, &paquets, nom), ["Mon appli", "Imposee"]);
    assert_eq!(applications(&taches, &paquets, |_| None), ["Active", "Imposee"]);
}

#[test]
fn le_dossier_temporaire_en_a_l_air() {
    for oui in [r"C:\a\AppData\Local\Temp", r"D:\TMP\", r"C:\temp\session"] {
        assert!(est_temporaire(Path::new(oui)), "{oui}");
    }
    for non in [r"C:\a\Documents", r"C:\Temporaire", r"D:\", ""] {
        assert!(!est_temporaire(Path::new(non)), "{non}");
    }
}

#[test]
fn le_demarrage() {
    assert!(actif(None) && actif(Some(&[])) && actif(Some(&[2, 0])) && actif(Some(&[6])));
    assert!(!actif(Some(&[3, 0])) && !actif(Some(&[1])));
    let noms = |l: &[&str]| Some(l.iter().map(|n| n.to_string()).collect::<Vec<_>>());
    assert_eq!(reunir([None, None]), None);
    assert_eq!(reunir([None, noms(&[])]), None);
    assert_eq!(reunir([noms(&["Un", "Deux"]), None, noms(&["un", "Trois"])]), None);
    assert_eq!(reunir([noms(&["Un", "Deux"]), noms(&[]), noms(&["un", "Trois"])]), noms(&["Un", "Deux", "Trois"]));
    assert_eq!(cle_run(HKEY_CURRENT_USER, "Software\\Vigie\\CleAbsente", "Run"), noms(&[]));
}

/// Un faux dossier, retiré à la fin même si le test échoue.
struct Faux(PathBuf);

impl Faux {
    fn new(nom: &str) -> Faux {
        let d = std::env::temp_dir().join(format!("vigie-inventaire-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Faux(d)
    }

    /// Un fichier de `mio` Mio, sans rien écrire dedans.
    fn fichier(&self, chemin: &str, mio: u64) {
        let chemin = self.0.join(chemin);
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::File::create(chemin).unwrap().set_len(mio * 1024 * 1024).unwrap();
    }
}

impl Drop for Faux {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn un_dossier_demarrage() {
    let d = Faux::new("demarrage");
    for nom in ["desktop.ini", "Outil.lnk", "Coupe.lnk", "Autre.exe", "sous/dedans.lnk"] {
        d.fichier(nom, 0);
    }
    assert_eq!(dossier_demarrage(&d.0, |n| n != "Coupe.lnk").unwrap(), ["Autre", "Outil"]);
    assert_eq!(dossier_demarrage(&d.0.join("absent"), |_| true).unwrap(), [""; 0]);
}

#[test]
fn un_faux_dossier_temporaire() {
    let d = Faux::new("temporaire");
    let ailleurs = Faux::new("ailleurs");
    ailleurs.fichier("enorme", 500);
    d.fichier("a-la-racine", 100);
    d.fichier("petit/a", 1);
    d.fichier("gros/a", 20);
    d.fichier("gros/tres/profond/b", 30);
    d.fichier("moyen/a", 10);
    d.fichier("minuscule/a", 0);
    // Une jonction, qui se crée sans droits : son contenu ne doit pas compter
    for jonction in ["jonction", "gros\\jonction"] {
        let fait = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(d.0.join(jonction))
            .arg(&ailleurs.0)
            .output()
            .unwrap();
        assert!(fait.status.success(), "{fait:?}");
    }
    let t = temporaire(&d.0, LIMITE).unwrap();
    let mio = |go: f64| (go * 1024.0).round() as u64;
    assert!(!t.incomplet);
    assert_eq!(mio(t.go), 161);
    let gros: Vec<_> = t.plus_gros.iter().map(|(n, go)| (n.as_str(), mio(*go))).collect();
    assert_eq!(gros, [("gros", 50), ("moyen", 10), ("petit", 1)]);
    assert_eq!(mio(t.isoles), 100);
    assert!(temporaire(&d.0, Duration::ZERO).unwrap().incomplet);
    assert!(temporaire(&d.0.join("absent"), LIMITE).is_none());
}

#[test]
#[ignore = "affiche l'inventaire de ce PC"]
fn inventaire_reel() {
    let debut = Instant::now();
    let i = lire();
    println!("Lecture entière : {:?}", debut.elapsed());
    println!("démarrage : {:?}", i.demarrage);
    println!("économe : {:?} ; portable : {}", i.econome, i.portable);
    for b in &i.barrettes {
        println!("barrette : genre {}, {} MHz, « {} »", b.genre, b.reglee, b.reference);
    }
    for e in &i.ecrans {
        println!("{}, {} × {} : {} Hz, {} au plus", e.nom, e.largeur, e.hauteur, e.hz, e.hz_max);
    }
    println!("pilote : {:?}", i.pilote.as_ref().map(|p| (&p.nom, p.jours)));
    println!("allumé : {:.2} jours ; redémarrage attendu : {}", i.allume_jours, i.redemarrage_attendu);
    match &i.temporaire {
        Some(t) => println!(
            "temporaire : {:.2} Go, incomplet : {}, {:?}, isolés : {:.2} Go",
            t.go, t.incomplet, t.plus_gros, t.isoles
        ),
        None => println!("temporaire : illisible"),
    }
    println!("--- Constats (relevés de capteurs inventés) ---");
    let constats = examiner(&i, &releves());
    for c in &constats {
        println!("{:?} {} : {} {}", c.gravite, c.id, c.titre, c.mesure);
    }
    println!("résumé : {}", resume(&constats));
}
