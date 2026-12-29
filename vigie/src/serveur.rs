//! Un tout petit serveur web, pour le téléphone : une question, une réponse, et on raccroche. Ce qu'il répond est dans
//! telephone.rs.
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::thread::JoinHandle;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(5);
const ENTETES_MAX: u64 = 16 * 1024;
const CORPS_MAX: usize = 4 * 1024;
const A_LA_FOIS: usize = 32; // connexions
/// L'en-tête où la page met le code secret. Une page d'un autre site ne peut pas l'envoyer sans notre accord.
const CODE: &str = "x-vigie";
/// La page ne charge rien d'ailleurs, et ne s'affiche pas dans celle d'un autre.
const REGLES: &str =
    "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'";

#[derive(Debug, Default, PartialEq)]
pub struct Demande {
    pub methode: String,
    pub chemin: String,
    pub code: String,
    pub corps: Vec<u8>,
}

pub struct Reponse {
    pub statut: u16,
    pub genre: &'static str,
    pub corps: Vec<u8>,
}

impl Reponse {
    pub fn json(statut: u16, valeur: &serde_json::Value) -> Self {
        Reponse { statut, genre: "application/json", corps: valeur.to_string().into_bytes() }
    }
}

/// Le port est ouvert tant que ceci existe.
pub struct Ecoute {
    port: u16,
    arret: Arc<AtomicBool>,
    fil: Option<JoinHandle<()>>,
}

impl Ecoute {
    /// Sur toutes les cartes réseau du PC, mais on ne répond qu'aux appareils de la maison. Une version d'essai ne s'ouvre
    /// qu'à ce PC : sinon, le pare-feu de Windows poserait sa question à chaque compilation.
    pub fn ouvrir(port: u16, repondre: impl Fn(Demande) -> Reponse + Send + Sync + 'static) -> io::Result<Self> {
        let ou = if cfg!(debug_assertions) { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        let porte = TcpListener::bind((ou, port))?;
        let port = porte.local_addr()?.port();
        let arret = Arc::new(AtomicBool::new(false));
        let (fini, repondre, ouvertes) = (arret.clone(), Arc::new(repondre), Arc::new(AtomicUsize::new(0)));
        let fil = std::thread::spawn(move || {
            for visite in porte.incoming() {
                if fini.load(SeqCst) {
                    break;
                }
                let Ok(visite) = visite else {
                    std::thread::sleep(Duration::from_millis(100)); // une panne qui dure ne doit pas occuper le PC
                    continue;
                };
                let permis = visite.peer_addr().is_ok_and(|a| de_la_maison(a.ip()));
                if !permis || ouvertes.load(SeqCst) >= A_LA_FOIS {
                    continue;
                }
                ouvertes.fetch_add(1, SeqCst);
                let (repondre, place) = (repondre.clone(), Place(ouvertes.clone()));
                std::thread::spawn(move || {
                    let _place = place;
                    let _ = servir(&visite, &*repondre);
                });
            }
        });
        Ok(Ecoute { port, arret, fil: Some(fil) })
    }
}

impl Drop for Ecoute {
    /// Il attend une visite : on lui en fait une, pour qu'il voie qu'il faut fermer.
    fn drop(&mut self) {
        self.arret.store(true, SeqCst);
        let ici = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        if TcpStream::connect_timeout(&ici, Duration::from_secs(1)).is_ok()
            && let Some(fil) = self.fil.take()
        {
            let _ = fil.join();
        }
    }
}

/// Rendue même si la réponse a échoué en route.
struct Place(Arc<AtomicUsize>);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.fetch_sub(1, SeqCst);
    }
}

/// Les adresses qui ne servent que dans un réseau privé. Sur Internet, personne n'en a de pareilles.
fn de_la_maison(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(ip) if ip.is_private() || ip.is_loopback() || ip.is_link_local())
}

fn servir(visite: &TcpStream, repondre: &impl Fn(Demande) -> Reponse) -> io::Result<()> {
    visite.set_read_timeout(Some(PATIENCE))?;
    visite.set_write_timeout(Some(PATIENCE))?;
    let Some(demande) = lire(visite)? else { return Ok(()) };
    let Reponse { statut, genre, corps } = repondre(demande);
    // Le navigateur ne garde rien : après une nouvelle version de la vigie, la page est à jour
    let entetes = format!(
        "HTTP/1.1 {statut} \r\nContent-Type: {genre}\r\nContent-Length: {}\r\nConnection: close\r\n\
        Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
        Content-Security-Policy: {REGLES}\r\n\r\n",
        corps.len()
    );
    let mut sortie = visite;
    sortie.write_all(&[entetes.as_bytes(), &corps].concat())
}

/// Rien : ce n'est pas une demande qu'on comprend, ou elle est trop longue.
fn lire(source: impl Read) -> io::Result<Option<Demande>> {
    let mut source = BufReader::new(source);
    let mut entetes = source.by_ref().take(ENTETES_MAX);
    let mut ligne = String::new();
    entetes.read_line(&mut ligne)?;
    let mut mots = ligne.split_whitespace();
    let (Some(methode), Some(adresse)) = (mots.next(), mots.next()) else { return Ok(None) };
    let chemin = adresse.split('?').next().unwrap_or_default();
    let mut demande = Demande { methode: methode.into(), chemin: chemin.into(), ..Demande::default() };
    let mut longueur = 0;
    loop {
        let mut ligne = String::new();
        if entetes.read_line(&mut ligne)? == 0 {
            return Ok(None); // coupée avant la fin
        }
        let ligne = ligne.trim_end();
        if ligne.is_empty() {
            break;
        }
        let Some((nom, valeur)) = ligne.split_once(':') else { return Ok(None) };
        match nom.to_ascii_lowercase().as_str() {
            CODE => demande.code = valeur.trim().into(),
            "content-length" => match valeur.trim().parse() {
                Ok(n) if n <= CORPS_MAX => longueur = n,
                _ => return Ok(None),
            },
            _ => {}
        }
    }
    demande.corps = vec![0; longueur];
    source.read_exact(&mut demande.corps)?;
    Ok(Some(demande))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demander(port: u16, texte: &str) -> io::Result<String> {
        let mut visite = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(1))?;
        visite.write_all(texte.as_bytes())?;
        let mut reponse = String::new();
        visite.read_to_string(&mut reponse)?;
        Ok(reponse)
    }

    #[test]
    fn une_demande_et_sa_reponse_puis_le_port_se_ferme() {
        let echo =
            |d: Demande| Reponse { statut: 200, genre: "text/plain", corps: [d.code.as_bytes(), &d.corps].concat() };
        let ecoute = Ecoute::ouvrir(0, echo).unwrap();
        let port = ecoute.port;
        let recue = demander(port, "POST /a?b=1 HTTP/1.1\r\nX-Vigie: abc\r\nContent-Length: 3\r\n\r\n123").unwrap();
        assert!(recue.starts_with("HTTP/1.1 200 ") && recue.ends_with("\r\n\r\nabc123"), "{recue}");
        assert!(Ecoute::ouvrir(port, echo).is_err()); // déjà pris : à dire, pas à taire
        drop(ecoute);
        drop(Ecoute::ouvrir(port, echo).unwrap()); // aussitôt rallumé
    }

    #[test]
    fn ce_qui_n_est_pas_une_demande_est_ignore() {
        let lue = |texte: &str| lire(texte.as_bytes()).ok().flatten();
        let page = lue("GET /js/mobile.js?x HTTP/1.1\r\nHost: a\r\n\r\n").unwrap();
        assert_eq!((page.methode.as_str(), page.chemin.as_str(), page.corps.len()), ("GET", "/js/mobile.js", 0));
        let longue = format!("GET / HTTP/1.1\r\nA: {}\r\n\r\n", "a".repeat(20_000));
        for fausse in ["", "\r\n", "GET / HTTP/1.1\r\nHost: a", "GET / HTTP/1.1\r\nbizarre\r\n\r\n", &longue] {
            assert_eq!(lue(fausse), None);
        }
        for longueur in ["5000", "-1", "beaucoup"] {
            assert_eq!(lue(&format!("POST / HTTP/1.1\r\nContent-Length: {longueur}\r\n\r\n")), None);
        }
        assert_eq!(lue("POST / HTTP/1.1\r\nContent-Length: 9\r\n\r\ncourt"), None);
    }

    #[test]
    fn seulement_les_appareils_de_la_maison() {
        for (ip, attendu) in
            [("192.168.1.20", true), ("10.0.0.3", true), ("127.0.0.1", true), ("8.8.8.8", false), ("::1", false)]
        {
            assert_eq!(de_la_maison(ip.parse().unwrap()), attendu, "{ip}");
        }
    }
}
