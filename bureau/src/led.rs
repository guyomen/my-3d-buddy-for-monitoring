//! La LED de la station de jeu (ESP32) : une couleur selon la chaleur, un signal en cas de problème.
//!
//! Chaque couleur part avec « live=1 » : la station la garde en mémoire vive et l'éteint seule après 10 s sans nouvelles
//! (vigie fermée, PC en veille). La vigie ne prend qu'une LED éteinte : la quitter la rend donc telle qu'elle était. Une
//! couleur ou un effet choisi à la main n'est pas « live », c'est ainsi qu'on le reconnaît et qu'on n'y touche pas.
use crate::{annonces, capteurs, config, etat::Etat, moniteur::Vue};
use serde::Deserialize;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

type Rgb = [u8; 3];

const CHALEUR: [Rgb; 4] = [[0, 0, 255], [0, 255, 0], [255, 255, 0], [255, 0, 0]]; // bleu, vert, jaune, rouge
const TROP_CHAUD: Rgb = [255, 0, 255]; // mauve
const PLEIN: Rgb = [255; 3]; // blanc : un problème de mémoire ou de disque, pas de chaleur
const ANNONCE: Rgb = [0, 255, 255]; // cyan : le personnage a quelque chose à dire
const NOIR: Rgb = [0; 3];
const PAUSE: f64 = 5.0; // secondes avant de regarder si une LED prise par quelqu'un d'autre est libre
const ATTENTE_MAX: f64 = 60.0; // secondes entre deux essais quand la station est éteinte
const ECLATS_ESSAI: usize = 10; // demi-secondes de clignotement pendant un essai

/// Pendant un essai depuis les réglages, la surveillance se tait : elle prendrait ses couleurs pour celles d'un autre.
static ESSAI: AtomicBool = AtomicBool::new(false);

/// Deux couleurs qui alternent, et leurs durées en secondes. Fixe si la seconde dure 0.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Signal {
    gravite: usize,
    couleurs: [Rgb; 2],
    durees: [u64; 2],
}

impl Signal {
    fn fixe(gravite: usize, couleur: Rgb) -> Self {
        Signal { gravite, couleurs: [couleur; 2], durees: [1, 0] }
    }

    fn a(&self, seconde: u64) -> Rgb {
        let [une, autre] = self.durees;
        self.couleurs[usize::from(seconde % (une + autre) >= une)]
    }
}

/// Rien à montrer (`None`) quand les capteurs ont disparu : la LED s'éteint plutôt que de rassurer à tort.
fn choisir(etat: &Etat, chaleur: Option<usize>) -> Option<Signal> {
    let chaleur = chaleur.map(|palier| CHALEUR[palier]);
    let Some(p) = etat.problemes.first() else { return chaleur.map(|c| Signal::fixe(0, c)) };
    let chaud = p.mesure.ends_with("temperature") || p.mesure == "gpu_point_chaud";
    Some(match (p.niveau, chaud) {
        (1, true) => Signal::fixe(1, TROP_CHAUD),
        // Peut durer des jours (disque presque plein) : la chaleur reste visible entre deux éclairs
        (1, false) => Signal { gravite: 1, couleurs: [chaleur.unwrap_or(NOIR), PLEIN], durees: [4, 1] },
        _ => Signal { gravite: 2, couleurs: [if chaud { TROP_CHAUD } else { PLEIN }, NOIR], durees: [1, 1] },
    })
}

/// Une annonce clignote, sauf pendant une alerte. Gravité 0 : une LED éteinte à la main le reste.
fn avec_annonce(signal: Option<Signal>, annonce: bool) -> Option<Signal> {
    if !annonce || signal.is_some_and(|s| s.gravite > 1) {
        return signal;
    }
    Some(Signal { gravite: signal.map_or(0, |s| s.gravite), couleurs: [ANNONCE, NOIR], durees: [1, 1] })
}

/// Réponse de la station à toutes les requêtes. `timeout` : secondes avant l'extinction d'une couleur « live ».
#[derive(Deserialize)]
struct Reponse {
    mode: String,
    r: u8,
    g: u8,
    b: u8,
    live: bool,
    timeout: f64,
}

struct Station {
    adresse: String,
    /// Gardée tant qu'elle répond : chercher un nom en « .local » peut prendre des secondes.
    ip: Option<SocketAddr>,
    /// Les deux dernières couleurs envoyées, la plus récente d'abord : l'envoi d'une couleur a pu échouer.
    miennes: [Option<Rgb>; 2],
    gravite: usize,
    fin: f64,
    prochain: f64,
    echecs: u32,
    /// Éteinte à la main pendant que la vigie s'en servait : ne la rallumer que pour un nouveau problème, ou un plus grave.
    silence: Option<usize>,
}

impl Station {
    fn new(adresse: &str) -> Self {
        Station {
            adresse: adresse.into(),
            ip: None,
            miennes: [None; 2],
            gravite: 0,
            fin: 0.0,
            prochain: 0.0,
            echecs: 0,
            silence: None,
        }
    }

    fn demander(&mut self, requete: &str) -> Result<Reponse, String> {
        let ip = match self.ip {
            Some(ip) => ip,
            None => resoudre(&self.adresse)?,
        };
        self.ip = Some(ip);
        let json = capteurs::lire(&format!("http://{ip}/api/{requete}"))?;
        serde_json::from_value(json).map_err(|e| e.to_string())
    }

    /// Appelé chaque seconde ; `t` en secondes. Ne parle à la station que pour changer la couleur ou la prolonger.
    fn montrer(&mut self, gravite: usize, couleur: Rgb, t: f64) {
        let change = self.echecs == 0 && self.miennes[0].is_some_and(|c| c != couleur);
        if t < self.prochain && !change {
            return;
        }
        if self.proposer(gravite, couleur, t).is_ok() {
            self.echecs = 0;
            return;
        }
        self.echecs += 1;
        self.prochain = t + 2f64.powi(self.echecs as i32 - 1).min(ATTENTE_MAX);
        // Son adresse a pu changer. Et si elle a redémarré, sa LED éteinte n'est pas un choix de l'utilisateur
        (self.ip, self.fin) = (None, 0.0);
    }

    fn proposer(&mut self, gravite: usize, couleur: Rgb, t: f64) -> Result<(), String> {
        let e = self.demander("status")?;
        let eteinte = e.mode == "stop";
        let mienne = e.mode == "fix" && e.live && self.miennes.contains(&Some([e.r, e.g, e.b]));
        if eteinte && t + 1.0 < self.fin {
            self.silence = Some(self.gravite);
        } else if !eteinte && !e.live {
            self.silence = None; // elle ressert : une fois éteinte, la vigie pourra la reprendre
        }
        self.silence = self.silence.map(|s| s.min(gravite)); // problème passé : le prochain se verra
        if !(eteinte || mienne) || self.silence.is_some_and(|s| gravite <= s) {
            (self.miennes, self.fin, self.prochain) = ([None; 2], 0.0, t + PAUSE);
            return Ok(());
        }
        if self.miennes[0] != Some(couleur) {
            self.miennes = [Some(couleur), self.miennes[0]];
        }
        let [r, g, b] = couleur;
        let e = self.demander(&format!("fix?r={r}&g={g}&b={b}&live=1"))?;
        // Prolongée à mi-délai : il reste le temps d'un second essai avant l'extinction
        (self.gravite, self.fin, self.prochain) = (gravite, t + e.timeout, t + e.timeout / 2.0);
        Ok(())
    }
}

/// « nom », « nom:port » ou adresse IP. En IPv4 : une adresse IPv6 locale ne marche pas sans préciser la carte réseau.
fn resoudre(adresse: &str) -> Result<SocketAddr, String> {
    let mut trouvees =
        adresse.to_socket_addrs().or_else(|_| (adresse, 80).to_socket_addrs()).map_err(|e| e.to_string())?;
    trouvees.find(SocketAddr::is_ipv4).ok_or_else(|| "pas d'adresse IPv4".into())
}

/// La couleur à l'intensité voulue, en %.
fn doser(couleur: Rgb, intensite: f64) -> Rgb {
    couleur.map(|c| (f64::from(c) * intensite / 100.0).round() as u8)
}

/// Suit les réglages du moment. Désactivée, la station n'entend plus rien et s'éteint seule.
fn suivre(station: &mut Option<Station>, led: &config::Led, signal: Option<Signal>, t: Duration) {
    if !led.active {
        *station = None;
        return;
    }
    if station.as_ref().is_some_and(|s| s.adresse != led.adresse) {
        *station = None;
    }
    let station = station.get_or_insert_with(|| Station::new(&led.adresse));
    if let Some(signal) = signal {
        station.montrer(signal.gravite, doser(signal.a(t.as_secs()), led.intensite), t.as_secs_f64());
    }
}

/// Dans son propre fil : une station lente ou absente ne retarde jamais la surveillance.
pub fn demarrer(vue: Vue) {
    std::thread::spawn(move || {
        let (mut station, debut) = (None, Instant::now());
        loop {
            if !ESSAI.load(Relaxed) {
                let i = vue.instantane();
                let signal = avec_annonce(choisir(&i.etat, i.chaleur), annonces::eclat());
                suivre(&mut station, &vue.cfg().led, signal, debut.elapsed());
            }
            // Jusqu'à la seconde suivante, pour un clignotement régulier
            std::thread::sleep(Duration::from_secs(1) - Duration::from_nanos(debut.elapsed().subsec_nanos().into()));
        }
    });
}

/// Le bouton « Tester » des réglages : fait clignoter la station quelques secondes. Bloque pendant ce temps.
pub fn tester(adresse: &str, intensite: f64) -> Result<(), String> {
    if ESSAI.swap(true, Relaxed) {
        return Err("Un essai est déjà en cours.".into());
    }
    let resultat = essayer(&mut Station::new(adresse), intensite, || std::thread::sleep(Duration::from_millis(500)));
    ESSAI.store(false, Relaxed);
    resultat
}

fn essayer(station: &mut Station, intensite: f64, attendre: impl Fn()) -> Result<(), String> {
    let absente = format!("La station ne répond pas à l'adresse « {} ».", station.adresse);
    for eclat in 0..ECLATS_ESSAI {
        let e = station.demander("status").map_err(|_| absente.clone())?;
        let eteinte = e.mode == "stop";
        if !eteinte && !e.live {
            return Err("La LED est réglée à la main : je n'y touche pas. Éteignez-la depuis la station, puis \
                        réessayez."
                .into());
        }
        if eteinte && eclat > 0 {
            break; // éteinte à la main pendant l'essai
        }
        let [r, g, b] = doser([ANNONCE, NOIR][eclat % 2], intensite);
        station.demander(&format!("fix?r={r}&g={g}&b={b}&live=1")).map_err(|_| absente.clone())?;
        attendre();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etat::Probleme;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex, MutexGuard};

    const BLEU: Rgb = CHALEUR[0];
    const VERT: Rgb = CHALEUR[1];
    const JAUNE: Rgb = CHALEUR[2];
    const ROUGE: Rgb = CHALEUR[3];

    fn probleme(mesure: &'static str, niveau: usize) -> Etat {
        Etat { problemes: vec![Probleme { mesure, niveau }], ..Etat::simple("attention") }
    }

    #[test]
    fn un_signal_different_pour_chaque_probleme() {
        for (etat, attendu) in [
            (probleme("cpu_temperature", 1), [TROP_CHAUD; 6]),
            (probleme("ram", 1), [BLEU, BLEU, BLEU, BLEU, PLEIN, BLEU]),
            (probleme("gpu_point_chaud", 2), [TROP_CHAUD, NOIR, TROP_CHAUD, NOIR, TROP_CHAUD, NOIR]),
            (probleme("ram", 2), [PLEIN, NOIR, PLEIN, NOIR, PLEIN, NOIR]),
        ] {
            let signal = choisir(&etat, Some(0)).unwrap();
            assert_eq!([0, 1, 2, 3, 4, 5].map(|s| signal.a(s)), attendu, "{etat:?}");
        }
        // Le mauve attend que l'humeur passe à « attention »
        assert_eq!(choisir(&Etat::simple("tranquille"), Some(3)), Some(Signal::fixe(0, ROUGE)));
        assert_eq!(choisir(&Etat::simple("deconnecte"), None), None);
    }

    #[test]
    fn une_annonce_clignote_sauf_pendant_une_alerte() {
        let couleurs = |etat: &Etat, annonce| avec_annonce(choisir(etat, Some(0)), annonce).map(|s| [s.a(0), s.a(1)]);
        assert_eq!(couleurs(&Etat::simple("tranquille"), true), Some([ANNONCE, NOIR]));
        assert_eq!(couleurs(&Etat::simple("tranquille"), false), Some([BLEU; 2]));
        assert_eq!(couleurs(&probleme("ram", 2), true), Some([PLEIN, NOIR]));
        assert_eq!(avec_annonce(None, true).unwrap().gravite, 0); // même sans capteurs
    }

    /// Une fausse station : mêmes réponses que le firmware, sans l'extinction automatique.
    struct Fausse {
        requetes: Vec<String>,
        mode: &'static str,
        rgb: Rgb,
        live: bool,
        muette: bool,
    }

    impl Fausse {
        fn regler(&mut self, mode: &'static str, rgb: Rgb, live: bool) {
            (self.mode, self.rgb, self.live) = (mode, rgb, live);
        }

        fn etat(&self) -> (&'static str, Rgb) {
            (self.mode, self.rgb)
        }

        fn couleurs_recues(&mut self) -> usize {
            self.requetes.drain(..).filter(|r| r.starts_with("fix")).count()
        }
    }

    fn fausse_station() -> (Station, Arc<Mutex<Fausse>>) {
        let serveur = TcpListener::bind("127.0.0.1:0").unwrap();
        let station = Station::new(&serveur.local_addr().unwrap().to_string());
        let fausse =
            Arc::new(Mutex::new(Fausse { requetes: vec![], mode: "stop", rgb: NOIR, live: false, muette: false }));
        let partagee = fausse.clone();
        std::thread::spawn(move || {
            for connexion in serveur.incoming() {
                let mut connexion = connexion.unwrap();
                let lignes = BufReader::new(connexion.try_clone().unwrap()).lines();
                let entete: Vec<String> = lignes.map_while(Result::ok).take_while(|l| !l.is_empty()).collect();
                let requete = entete[0].split(' ').nth(1).unwrap().strip_prefix("/api/").unwrap().to_string();
                let mut f = partagee.lock().unwrap();
                if !f.muette && requete.starts_with("fix") {
                    let valeurs: Vec<u8> =
                        requete.split(['=', '&']).skip(1).step_by(2).map(|v| v.parse().unwrap()).collect();
                    f.regler("fix", [valeurs[0], valeurs[1], valeurs[2]], valeurs[3] == 1);
                }
                f.requetes.push(requete);
                if !f.muette {
                    let ([r, g, b], mode, live) = (f.rgb, f.mode, f.live);
                    let timeout = if live { 10.0 } else { 0.0 };
                    let corps =
                        format!(r#"{{"mode":"{mode}","r":{r},"g":{g},"b":{b},"live":{live},"timeout":{timeout:.1}}}"#);
                    let _ = write!(connexion, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{corps}", corps.len());
                }
            }
        });
        (station, fausse)
    }

    fn ouvrir(f: &Arc<Mutex<Fausse>>) -> MutexGuard<'_, Fausse> {
        f.lock().unwrap()
    }

    #[test]
    fn n_envoie_que_les_changements() {
        let (mut s, f) = fausse_station();
        (0..60).for_each(|t| s.montrer(0, BLEU, t as f64));
        assert_eq!(ouvrir(&f).requetes[..2], ["status", "fix?r=0&g=0&b=255&live=1"]);
        assert_eq!(ouvrir(&f).couleurs_recues(), 12); // une, puis prolongée toutes les 5 s
        s.montrer(0, VERT, 60.0);
        s.montrer(0, VERT, 61.0);
        assert_eq!(ouvrir(&f).couleurs_recues(), 1); // un changement part aussitôt
        assert_eq!(ouvrir(&f).rgb, VERT);
    }

    #[test]
    fn ne_touche_pas_a_ce_que_l_utilisateur_a_choisi() {
        let (mut s, f) = fausse_station();
        for (mode, rgb, live) in
            [("fix", ROUGE, false), ("wave", BLEU, false), ("fix", BLEU, false), ("fix", VERT, true)]
        {
            s.montrer(0, BLEU, s.prochain);
            ouvrir(&f).regler(mode, rgb, live);
            s.montrer(2, JAUNE, s.prochain - 1.0); // même pour une alerte
            (0..20).for_each(|_| s.montrer(2, TROP_CHAUD, s.prochain));
            assert_eq!(ouvrir(&f).etat(), (mode, rgb));
            ouvrir(&f).regler("stop", NOIR, false); // éteinte : elle est de nouveau libre
            s.montrer(0, BLEU, s.prochain);
            assert_eq!(ouvrir(&f).rgb, BLEU, "{mode}");
        }
    }

    #[test]
    fn eteinte_a_la_main_elle_le_reste_sauf_probleme_nouveau() {
        let (mut s, f) = fausse_station();
        s.montrer(0, BLEU, 0.0);
        ouvrir(&f).regler("stop", NOIR, false);
        (1..100).for_each(|t| s.montrer(0, VERT, t as f64));
        assert_eq!(ouvrir(&f).mode, "stop");
        (100..110).for_each(|t| s.montrer(1, TROP_CHAUD, t as f64));
        assert_eq!(ouvrir(&f).rgb, TROP_CHAUD);
        ouvrir(&f).regler("stop", NOIR, false); // ce problème-là aussi, on ne veut plus le voir
        (110..120).for_each(|t| s.montrer(1, TROP_CHAUD, t as f64));
        assert_eq!(ouvrir(&f).mode, "stop");
        (120..130).for_each(|t| s.montrer(0, VERT, t as f64));
        (130..140).for_each(|t| s.montrer(1, TROP_CHAUD, t as f64)); // le suivant, si
        assert_eq!(ouvrir(&f).rgb, TROP_CHAUD);
        ouvrir(&f).couleurs_recues();
        (140..150).for_each(|t| s.montrer(0, VERT, t as f64));
        assert_eq!(ouvrir(&f).couleurs_recues(), 0); // fini : elle s'éteindra toute seule
        ouvrir(&f).regler("fix", ROUGE, false); // l'allumer puis l'éteindre la rend à la vigie
        (150..160).for_each(|t| s.montrer(0, VERT, t as f64));
        ouvrir(&f).regler("stop", NOIR, false);
        (160..170).for_each(|t| s.montrer(0, VERT, t as f64));
        assert_eq!(ouvrir(&f).rgb, VERT);
    }

    #[test]
    fn station_absente_puis_revenue() {
        let (mut s, f) = fausse_station();
        s.montrer(0, BLEU, 0.0);
        ouvrir(&f).muette = true;
        ouvrir(&f).requetes.clear();
        // Essais aux secondes 1, 2, 4, 8, 16, 32, 64, puis chaque minute ; les changements de couleur n'y font rien
        (1..600).for_each(|t| s.montrer(0, [BLEU, VERT][t % 2], t as f64));
        assert_eq!((ouvrir(&f).requetes.len(), s.ip), (15, None));
        ouvrir(&f).muette = false;
        ouvrir(&f).regler("stop", NOIR, false); // elle a redémarré : ce n'est pas un choix de l'utilisateur
        (600..660).for_each(|t| s.montrer(0, ROUGE, t as f64));
        assert_eq!((ouvrir(&f).rgb, s.echecs), (ROUGE, 0));
    }

    #[test]
    fn coupee_rallumee_ou_deplacee() {
        let ((premiere, f), (seconde, g)) = (fausse_station(), fausse_station());
        let mut led = config::Led { active: false, adresse: premiere.adresse, intensite: 100.0 };
        let (mut s, bleu) = (None, Some(Signal::fixe(0, BLEU)));
        let mut secondes = |led: &config::Led, de: u64, a: u64| {
            (de..a).for_each(|t| suivre(&mut s, led, bleu, Duration::from_secs(t)));
        };
        secondes(&led, 0, 20);
        assert!(ouvrir(&f).requetes.is_empty());
        led.active = true;
        secondes(&led, 20, 30);
        assert_eq!(ouvrir(&f).rgb, BLEU);
        led.intensite = 20.0;
        secondes(&led, 30, 31);
        assert_eq!(ouvrir(&f).rgb, [0, 0, 51]); // aussitôt
        led.active = false;
        ouvrir(&f).requetes.clear();
        secondes(&led, 31, 60);
        assert!(ouvrir(&f).requetes.is_empty());
        ouvrir(&f).regler("stop", NOIR, false); // l'extinction automatique
        led.active = true;
        secondes(&led, 60, 61);
        assert_eq!(ouvrir(&f).rgb, [0, 0, 51]);
        led.adresse = seconde.adresse;
        ouvrir(&f).requetes.clear();
        secondes(&led, 61, 70);
        assert_eq!((ouvrir(&g).rgb, ouvrir(&f).requetes.len()), ([0, 0, 51], 0));
    }

    #[test]
    fn un_essai_respecte_la_led_reglee_a_la_main() {
        let (mut s, f) = fausse_station();
        essayer(&mut s, 100.0, || {}).unwrap();
        assert_eq!(ouvrir(&f).couleurs_recues(), ECLATS_ESSAI);
        ouvrir(&f).regler("fix", ROUGE, false);
        assert!(essayer(&mut s, 100.0, || {}).unwrap_err().contains("à la main"));
        assert_eq!(ouvrir(&f).rgb, ROUGE);
        assert_eq!(ouvrir(&f).couleurs_recues(), 0);
        ouvrir(&f).muette = true;
        assert!(essayer(&mut s, 100.0, || {}).unwrap_err().contains("ne répond pas"));
    }

    #[test]
    fn adresses() {
        assert_eq!(resoudre("192.168.4.1").unwrap().to_string(), "192.168.4.1:80");
        assert_eq!(resoudre("127.0.0.1:5000").unwrap().to_string(), "127.0.0.1:5000");
        assert!(resoudre("::1").is_err());
    }
}
