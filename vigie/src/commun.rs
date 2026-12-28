//! Ce qui sert à plusieurs fichiers, et qu'on ne veut écrire qu'une fois.
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// Ouvre un verrou, même si un fil s'est arrêté en plein travail : mieux vaut une valeur un peu vieille qu'une vigie arrêtée.
pub fn ouvrir<T>(verrou: &Mutex<T>) -> MutexGuard<'_, T> {
    verrou.lock().unwrap_or_else(|e| e.into_inner())
}

/// Pour demander quelque chose sur Internet, en https seulement. On ne dit rien de soi, à part le nom « vigie ».
pub fn internet(delai: Duration) -> ureq::Agent {
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    let reglages = ureq::Agent::config_builder().https_only(true).tls_config(tls).user_agent("vigie");
    reglages.timeout_global(Some(delai)).build().into()
}

/// Un dossier, ou une page dans le navigateur.
pub fn explorer(quoi: impl AsRef<std::ffi::OsStr>) {
    let _ = std::process::Command::new("explorer.exe").arg(quoi).spawn();
}
