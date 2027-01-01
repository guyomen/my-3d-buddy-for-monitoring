// D'où viennent les données : l'application, en Rust. Sans elle (voir ?humeur=, dans main.js), l'appel échoue.
const demander = async (commande, details) => window.__TAURI__.core.invoke(commande, details);

export const lireEtat = () => demander("etat");
export const lireHistorique = () => demander("historique");
/** Un modèle 3D ajouté par le menu. */
export const lireModele = (nom) => demander("modele", { nom });
/** Une danse ajoutée par le menu, et sa musique : aucun octet si elle n'en a pas. */
export const lireDanse = (nom) => demander("danse", { nom });
export const lireMusique = (nom) => demander("musique", { nom });
/** The fans, where they sit and how they turn; then the window that sets them up. */
export const readFans = () => demander("fan_state");
export const openFans = () => demander("open_fans");
