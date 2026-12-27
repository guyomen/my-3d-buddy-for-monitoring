// Création d'éléments. Les textes passent toujours par textContent : un nom de matériel n'est jamais du HTML.
export function el(balise, { classe, texte, ...attributs } = {}, ...enfants) {
  return remplir(document.createElement(balise), classe, texte, attributs, enfants);
}
export function svg(balise, { classe, texte, ...attributs } = {}, ...enfants) {
  return remplir(document.createElementNS("http://www.w3.org/2000/svg", balise), classe, texte, attributs, enfants);
}
function remplir(noeud, classe, texte, attributs, enfants) {
  if (classe) noeud.setAttribute("class", classe);
  if (texte != null) noeud.textContent = texte;
  for (const [nom, valeur] of Object.entries(attributs)) noeud.setAttribute(nom, valeur);
  noeud.append(...enfants);
  return noeud;
}
