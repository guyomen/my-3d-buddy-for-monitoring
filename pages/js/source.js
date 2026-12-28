// D'où viennent les données : l'application, en Rust. Sans elle (voir ?humeur=, dans main.js), l'appel échoue.
const demander = async (commande, details) => window.__TAURI__.core.invoke(commande, details);

export const lireEtat = () => demander("etat");
export const lireHistorique = () => demander("historique");
/** Un modèle 3D ajouté par le menu. */
export const lireModele = (nom) => demander("modele", { nom });
