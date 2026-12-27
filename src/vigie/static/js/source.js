// D'où viennent les données : l'application de bureau (Tauri) ou le serveur web.
const tauri = window.__TAURI__?.core;

const json = async (url) => {
  const reponse = await fetch(url, { signal: AbortSignal.timeout(8000) });
  if (!reponse.ok) throw new Error(`${url} : ${reponse.status}`);
  return reponse.json();
};

export const lireEtat = () => (tauri ? tauri.invoke("etat") : json("/api/etat"));
/** Un modèle 3D ajouté par le menu. Application de bureau seulement. */
export const lireModele = (nom) => tauri.invoke("modele", { nom });
export const lireHistorique = () => (tauri ? tauri.invoke("historique") : json("/api/historique"));
