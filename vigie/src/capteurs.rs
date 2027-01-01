//! Lecture des capteurs servis par LibreHardwareMonitor (data.json), ramenés à un relevé simple.
//!
//! LibreHardwareMonitor tourne en administrateur et lit le matériel ; la vigie n'a donc besoin d'aucun droit.
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;

pub type Mesures = BTreeMap<&'static str, Option<f64>>;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Releve {
    pub cpu: Option<Cpu>,
    pub gpu: Option<Gpu>,
    pub ram: Option<Memoire>,
    pub virtuelle: Option<Memoire>,
    pub disques: Vec<Disque>,
    pub ventilateurs: Vec<Ventilateur>,
    /// Pour les commander, voir fans.rs. Les pages et le téléphone ne les reçoivent pas.
    #[serde(skip)]
    pub commandes: Vec<Commande>,
}

/// Un ventilateur commandable : ce qu'il reçoit et comme il tourne.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Commande {
    pub id: String,
    /// LibreHardwareMonitor's own names: the control ("Fan #1") and its chip, to tell two alike apart.
    pub name: String,
    pub chip: String,
    /// En %, quand un logiciel commande ; rien quand c'est le BIOS (« - »).
    pub valeur: Option<f64>,
    /// En tr/min, 0 compris.
    pub vitesse: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cpu {
    pub nom: String,
    pub charge: Option<f64>,
    pub temperature: Option<f64>,
    pub puissance: Option<f64>,
    pub frequence: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Gpu {
    pub nom: String,
    pub charge: Option<f64>,
    pub temperature: Option<f64>,
    pub point_chaud: Option<f64>,
    pub memoire: Option<f64>,
    pub memoire_utilisee: Option<f64>,
    pub memoire_totale: Option<f64>,
    pub puissance: Option<f64>,
    pub ventilateur: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Memoire {
    pub charge: Option<f64>,
    pub utilisee: Option<f64>,
    pub totale: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Disque {
    pub nom: String,
    pub temperature: Option<f64>,
    pub espace: Option<f64>,
    pub libre: Option<f64>,
    pub total: Option<f64>,
    pub lecture: Option<f64>,
    pub ecriture: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Ventilateur {
    pub nom: String,
    pub vitesse: f64,
}

/// La tâche planifiée que crée LibreHardwareMonitor avec son option « Run On Windows Startup ». Elle le lance en
/// administrateur sans rien demander : la vigie, elle, n'a besoin d'aucun droit.
const TACHE: &str = "LibreHardwareMonitor";

fn tache(action: &str) -> bool {
    const SANS_FENETRE: u32 = 0x0800_0000;
    let mut commande = Command::new("schtasks.exe");
    commande.args([action, "/tn", TACHE]).creation_flags(SANS_FENETRE);
    commande.output().is_ok_and(|r| r.status.success())
}

/// Sans effet s'il tourne déjà. `false` si la tâche n'existe pas.
pub fn lancer() -> bool {
    tache("/run")
}

/// Le ferme d'abord : figé, il continue de répondre, avec de vieilles valeurs.
pub fn relancer() -> bool {
    if tache("/end") {
        std::thread::sleep(Duration::from_secs(2)); // sinon Windows le croit encore ouvert
    }
    lancer()
}

pub fn lire(url: &str) -> Result<Value, String> {
    // Sans proxy : le serveur est sur ce PC
    let client: ureq::Agent =
        ureq::Agent::config_builder().proxy(None).timeout_global(Some(Duration::from_secs(3))).build().into();
    let mut reponse = client.get(url).call().map_err(|e| e.to_string())?;
    let corps = reponse.body_mut().read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&corps).map_err(|e| e.to_string())
}

/// « 58,0 °C », « 278.5 KB/s » : LibreHardwareMonitor met en forme selon la langue de Windows.
/// Mémoire et disque reviennent en Go, débits en octets par seconde.
fn convertir(texte: &str) -> Option<f64> {
    let texte = texte.trim();
    let fin = texte.find(|c: char| !(c.is_ascii_digit() || "-.,".contains(c))).unwrap_or(texte.len());
    let nombre: f64 = texte[..fin].replace(',', ".").parse().ok()?;
    let facteur = match texte[fin..].trim() {
        "MB" => 1.0 / 1024.0,
        "TB" | "KB/s" => 1024.0,
        "MB/s" => 1024.0 * 1024.0,
        "GB/s" => 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    Some(nombre * facteur)
}

/// Un composant et ses capteurs (genre, nom, valeur), dans l'ordre de LibreHardwareMonitor.
struct Materiel {
    identifiant: String,
    nom: String,
    capteurs: Vec<(String, String, f64)>,
}

impl Materiel {
    fn premier(&self, genre: &str, noms: &[&str]) -> Option<f64> {
        noms.iter().find_map(|nom| self.capteurs.iter().find(|(g, n, _)| g == genre && n == nom).map(|c| c.2))
    }

    fn temperature(&self, noms: &[&str]) -> Option<f64> {
        self.premier("Temperature", noms).filter(|t| *t > 0.0) // 0 °C : capteur muet
    }

    fn cpu(&self) -> Cpu {
        let horloges = self.capteurs.iter().filter(|(g, n, _)| g == "Clock" && n != "Bus Speed");
        Cpu {
            nom: self.nom.clone(),
            charge: self.premier("Load", &["CPU Total"]),
            temperature: self.temperature(&[
                "CPU Package",
                "Core (Tctl/Tdie)",
                "Core (Tctl)",
                "Core (Tdie)",
                "Core Max",
            ]),
            puissance: self.premier("Power", &["CPU Package", "Package"]),
            frequence: horloges.map(|c| c.2).reduce(f64::max),
        }
    }

    fn gpu(&self) -> Gpu {
        let utilisee = self.premier("SmallData", &["GPU Memory Used", "D3D Dedicated Memory Used"]);
        let totale = self.premier("SmallData", &["GPU Memory Total", "D3D Dedicated Memory Total"]);
        Gpu {
            nom: self.nom.clone(),
            charge: self.premier("Load", &["GPU Core", "D3D 3D"]),
            temperature: self.temperature(&["GPU Core"]),
            point_chaud: self.temperature(&["GPU Hot Spot"]),
            memoire: utilisee.zip(totale.filter(|t| *t > 0.0)).map(|(u, t)| 100.0 * u / t),
            memoire_utilisee: utilisee,
            memoire_totale: totale,
            puissance: self.premier("Power", &["GPU Package", "GPU Power"]),
            ventilateur: self.premier("Fan", &["GPU Fan", "GPU Fan 1"]),
        }
    }

    fn memoire(&self) -> Memoire {
        let utilisee = self.premier("Data", &["Memory Used"]);
        Memoire {
            charge: self.premier("Load", &["Memory"]),
            utilisee,
            totale: utilisee.zip(self.premier("Data", &["Memory Available"])).map(|(u, l)| u + l),
        }
    }

    fn disque(&self) -> Disque {
        Disque {
            nom: self.nom.clone(),
            temperature: self.temperature(&["Composite Temperature", "Temperature", "Temperature #1"]),
            espace: self.premier("Load", &["Used Space"]),
            libre: self.premier("Data", &["Free Space"]),
            total: self.premier("Data", &["Total Space"]),
            lecture: self.premier("Throughput", &["Read Rate"]),
            ecriture: self.premier("Throughput", &["Write Rate"]),
        }
    }
}

/// Parcourt l'arbre ; chaque capteur va au matériel le plus proche au-dessus de lui.
fn parcourir(noeud: &Value, actuel: Option<usize>, trouves: &mut Vec<Materiel>) {
    let texte = |cle: &str| noeud[cle].as_str().unwrap_or_default();
    let mut actuel = actuel;
    if !texte("HardwareId").is_empty() {
        actuel = Some(trouves.len());
        trouves.push(Materiel { identifiant: texte("HardwareId").into(), nom: texte("Text").into(), capteurs: vec![] });
    }
    if let (Some(i), false) = (actuel, texte("SensorId").is_empty()) {
        let brut = if texte("RawValue").is_empty() { texte("Value") } else { texte("RawValue") };
        if let Some(valeur) = convertir(brut) {
            trouves[i].capteurs.push((texte("Type").into(), texte("Text").into(), valeur));
        }
    }
    for enfant in noeud["Children"].as_array().into_iter().flatten() {
        parcourir(enfant, actuel, trouves);
    }
}

/// Les capteurs d'un genre, avec leur identifiant : « - » aussi, que `parcourir` laisse de côté. Avec leur nom et celui de
/// leur matériel.
fn capteurs_du_genre<'a>(noeud: &'a Value, genre: &str, chip: &'a str, trouves: &mut Vec<Trouve<'a>>) {
    let chip = if noeud["HardwareId"].is_string() { noeud["Text"].as_str().unwrap_or_default() } else { chip };
    if noeud["Type"] == genre
        && let Some(id) = noeud["SensorId"].as_str()
    {
        let brut = noeud["RawValue"].as_str().filter(|b| !b.is_empty()).or_else(|| noeud["Value"].as_str());
        let name = noeud["Text"].as_str().unwrap_or_default();
        trouves.push(Trouve { id, name, chip, valeur: brut.and_then(convertir) });
    }
    for enfant in noeud["Children"].as_array().into_iter().flatten() {
        capteurs_du_genre(enfant, genre, chip, trouves);
    }
}

struct Trouve<'a> {
    id: &'a str,
    name: &'a str,
    chip: &'a str,
    valeur: Option<f64>,
}

/// La vitesse de « …/control/0 » est « …/fan/0 ».
pub fn commandes(arbre: &Value) -> Vec<Commande> {
    let (mut commandes, mut vitesses) = (vec![], vec![]);
    capteurs_du_genre(arbre, "Control", "", &mut commandes);
    capteurs_du_genre(arbre, "Fan", "", &mut vitesses);
    commandes
        .into_iter()
        .map(|Trouve { id, name, chip, valeur }| {
            let fan = id.replace("/control/", "/fan/");
            let vitesse = vitesses.iter().find(|autre| autre.id == fan).and_then(|v| v.valeur);
            Commande { id: id.into(), name: name.into(), chip: chip.into(), valeur, vitesse }
        })
        .collect()
}

pub fn extraire(arbre: &Value) -> Result<Releve, String> {
    let mut materiels = vec![];
    parcourir(arbre, None, &mut materiels);
    let mut r = Releve { commandes: commandes(arbre), ..Releve::default() };
    for m in &materiels {
        let famille = m.identifiant.trim_matches('/').split('/').next().unwrap_or_default();
        match famille {
            "intelcpu" | "amdcpu" => {
                r.cpu.get_or_insert_with(|| m.cpu());
            }
            f if f.starts_with("gpu") => {
                // Plusieurs cartes : celle qui a le plus de mémoire, pas la puce intégrée
                let (gpu, taille) = (m.gpu(), |g: &Gpu| g.memoire_totale.unwrap_or(0.0));
                if r.gpu.as_ref().is_none_or(|retenue| taille(&gpu) > taille(retenue)) {
                    r.gpu = Some(gpu);
                }
            }
            "ram" => r.ram = Some(m.memoire()),
            // « virtual RAM » : RAM + fichier d'échange, pas la mémoire de la carte graphique
            "vram" => r.virtuelle = Some(m.memoire()),
            _ if m.premier("Load", &["Used Space", "Total Activity"]).is_some() => r.disques.push(m.disque()),
            "lpc" => r.ventilateurs.extend(
                m.capteurs
                    .iter()
                    .filter(|(genre, _, vitesse)| genre == "Fan" && *vitesse > 0.0)
                    .map(|(_, nom, vitesse)| Ventilateur { nom: nom.clone(), vitesse: *vitesse }),
            ),
            _ => {}
        }
    }
    if r.cpu.is_none() && r.gpu.is_none() && r.ram.is_none() {
        return Err("aucun capteur dans la réponse".into());
    }
    Ok(r)
}

/// Les valeurs suivies dans le temps et comparées aux seuils ; pour les disques, la pire.
pub fn mesures(r: &Releve) -> Mesures {
    let pire = |lire: fn(&Disque) -> Option<f64>| r.disques.iter().filter_map(lire).reduce(f64::max);
    let (cpu, gpu) = (r.cpu.as_ref(), r.gpu.as_ref());
    BTreeMap::from([
        ("cpu_temperature", cpu.and_then(|c| c.temperature)),
        ("cpu_charge", cpu.and_then(|c| c.charge)),
        ("gpu_temperature", gpu.and_then(|g| g.temperature)),
        ("gpu_point_chaud", gpu.and_then(|g| g.point_chaud)),
        ("gpu_charge", gpu.and_then(|g| g.charge)),
        ("gpu_memoire", gpu.and_then(|g| g.memoire)),
        ("ram", r.ram.as_ref().and_then(|m| m.charge)),
        ("memoire_virtuelle", r.virtuelle.as_ref().and_then(|m| m.charge)),
        ("disque_temperature", pire(|d| d.temperature)),
        ("disque_espace", pire(|d| d.espace)),
    ])
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    fn capteur(genre: &str, nom: &str, valeur: &str) -> Value {
        json!({"Text": nom, "SensorId": "/x", "Type": genre, "Value": valeur, "RawValue": valeur, "Children": []})
    }

    fn materiel(identifiant: &str, nom: &str, capteurs: Vec<Value>) -> Value {
        // LibreHardwareMonitor range les capteurs par genre dans des nœuds sans identifiant
        json!({"Text": nom, "HardwareId": identifiant, "Children": [{"Text": "Groupe", "Children": capteurs}]})
    }

    /// Extrait d'une vraie réponse (i5-12600K, RX 6600 XT, Windows en français).
    pub fn arbre(cpu: &str, ram: &str) -> Value {
        json!({"Text": "Sensor", "Children": [{"Text": "PC", "Children": [
            {"Text": "Carte mère", "HardwareId": "/motherboard", "Children": [materiel("/lpc/it8689e/0", "ITE", vec![
                capteur("Fan", "Fan #1", "827 RPM"), capteur("Fan", "Fan #2", "0 RPM")])]},
            materiel("/intelcpu/0", "i5-12600K", vec![capteur("Load", "CPU Total", "29,9 %"),
                capteur("Temperature", "Core Max", "52,0 °C"), capteur("Temperature", "CPU Package", cpu),
                capteur("Clock", "Bus Speed", "99,6 MHz"), capteur("Clock", "P-Core #1", "4483,5 MHz")]),
            materiel("/vram", "Virtual Memory", vec![capteur("Load", "Memory", "80,1 %")]),
            materiel("/ram", "Total Memory", vec![capteur("Load", "Memory", ram),
                capteur("Data", "Memory Used", "18,0 GB"), capteur("Data", "Memory Available", "14,0 GB")]),
            materiel("/gpu-amd/0", "RX 6600 XT", vec![capteur("Load", "GPU Core", "1,0 %"),
                capteur("Temperature", "GPU Core", "49,0 °C"), capteur("SmallData", "GPU Memory Used", "6144,0 MB"),
                capteur("SmallData", "GPU Memory Total", "8192,0 MB")]),
            materiel("/nvme/0", "SSD 980", vec![capteur("Load", "Used Space", "77,0 %"),
                capteur("Temperature", "Composite Temperature", "44,0 °C"),
                capteur("Temperature", "Critical Temperature", "84,0 °C"),
                capteur("Throughput", "Write Rate", "2048,0 B/s")])
        ]}]})
    }

    #[test]
    fn conversions() {
        for (texte, attendu) in [
            ("58,0 °C", Some(58.0)),
            ("58.5 °C", Some(58.5)),
            ("-3,0 °C", Some(-3.0)),
            ("8192,0 MB", Some(8.0)),
            ("2,0 KB/s", Some(2048.0)),
            ("0 RPM", Some(0.0)),
            ("NaN", None),
            ("-", None),
            ("", None),
        ] {
            assert_eq!(convertir(texte), attendu, "{texte}");
        }
    }

    #[test]
    fn une_vraie_reponse() {
        let r = extraire(&arbre("58,0 °C", "63,2 %")).unwrap();
        let cpu = r.cpu.as_ref().unwrap();
        assert_eq!((cpu.temperature, cpu.charge, cpu.frequence), (Some(58.0), Some(29.9), Some(4483.5)));
        assert_eq!(r.gpu.as_ref().unwrap().memoire, Some(75.0));
        assert_eq!(r.ram.as_ref().unwrap().totale, Some(32.0));
        assert_eq!(r.ventilateurs, [Ventilateur { nom: "Fan #1".into(), vitesse: 827.0 }]);
        let m = mesures(&r);
        assert_eq!(m["memoire_virtuelle"], Some(80.1)); // /vram n'est pas la mémoire de la carte graphique
        assert_eq!(m["disque_temperature"], Some(44.0)); // pas « Critical Temperature », qui est une limite
        assert_eq!(m["gpu_point_chaud"], None);
    }

    #[test]
    fn les_ventilateurs_commandables() {
        let capteur = |id: &str, genre: &str, valeur: &str| json!({"Text": "x", "SensorId": id, "Type": genre, "Value": valeur, "RawValue": valeur, "Children": []});
        let mut reponse = arbre("58,0 °C", "63,2 %");
        reponse["Children"].as_array_mut().unwrap().push(materiel(
            "/lpc/x/0",
            "ITE",
            vec![
                capteur("/lpc/x/0/control/0", "Control", "-"),
                capteur("/lpc/x/0/control/3", "Control", "40,0 %"),
                capteur("/lpc/x/0/fan/0", "Fan", "0 RPM"),
                capteur("/lpc/x/0/fan/3", "Fan", "996 RPM"),
            ],
        ));
        let r = extraire(&reponse).unwrap();
        let attendu = |id: &str, valeur, vitesse| {
            let (name, chip) = ("x".into(), "ITE".into());
            Commande { id: id.into(), name, chip, valeur, vitesse: Some(vitesse) }
        };
        assert_eq!(
            r.commandes,
            [attendu("/lpc/x/0/control/0", None, 0.0), attendu("/lpc/x/0/control/3", Some(40.0), 996.0)]
        );
        // Les pages et le téléphone reçoivent la même chose qu'avant
        assert!(serde_json::to_value(&r).unwrap().get("commandes").is_none());
    }

    #[test]
    fn deux_cartes_graphiques_la_plus_grosse_gagne() {
        let petite =
            materiel("/gpu-intel-integrated/0", "UHD", vec![capteur("SmallData", "GPU Memory Total", "128 MB")]);
        let grosse = materiel("/gpu-nvidia/0", "RTX", vec![capteur("SmallData", "GPU Memory Total", "12288 MB")]);
        for ordre in [json!([petite, grosse]), json!([grosse, petite])] {
            assert_eq!(extraire(&json!({"Children": ordre})).unwrap().gpu.unwrap().nom, "RTX");
        }
    }

    #[test]
    fn rien_a_lire() {
        assert!(extraire(&json!({"Children": []})).is_err());
        assert!(extraire(&json!("bonjour")).is_err());
        assert!(lire("http://127.0.0.1:9/data.json").is_err());
    }
}
