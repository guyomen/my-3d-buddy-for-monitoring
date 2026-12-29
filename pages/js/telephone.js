// La fenêtre « Téléphone… » : allumer la page du téléphone, montrer son QR code, lire les messages et y répondre.
import { el } from "./dom.js";
import { insecable } from "./format.js";

const $ = (id) => document.getElementById(id);
const demander = (commande, details) => window.__TAURI__.core.invoke(commande, details);
const heure = (t) => new Date(t * 1000).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
let affiches = "", occupe = false;

function afficherMessages(messages) {
  const nouveaux = JSON.stringify(messages);
  if (nouveaux === affiches) return;
  affiches = nouveaux;
  $("discussion").hidden = !messages.length;
  $("messages").replaceChildren(...messages.map((m) => el("li", { classe: m.du_pc ? "du-pc" : "" },
    el("span", { texte: insecable(m.texte || `(${m.action})`) }), el("small", { texte: [m.du_pc ? "Vous" : m.nom, heure(m.t)].filter(Boolean).join(" · ") }))));
  $("messages").scrollTop = $("messages").scrollHeight;
}

function afficher({ actif, lien, qr, erreur, messages }) {
  if (!occupe) $("actif").checked = actif;
  $("erreur").textContent = erreur ?? (actif && !lien ? "Le PC n'est relié à aucun réseau." : "");
  $("lien").hidden = !lien;
  if (lien && $("adresse").textContent !== lien) {
    $("adresse").textContent = lien;
    $("qr").src = `data:image/svg+xml,${encodeURIComponent(qr)}`;
  }
  afficherMessages(messages);
}

const rafraichir = async () => afficher(await demander("lire_telephone"));
const dire = (e) => { $("erreur").textContent = String(e); };

$("actif").addEventListener("change", async () => {
  occupe = $("actif").disabled = true;
  let echec = null;
  try { await demander("activer_telephone", { actif: $("actif").checked }); } catch (e) { echec = e; }
  occupe = $("actif").disabled = false;
  await rafraichir().catch(dire);
  if (echec) dire(echec);
});
$("changer").addEventListener("click", async () => {
  try {
    await demander("changer_code");
    await rafraichir();
    $("change").textContent = "C'est fait : chaque téléphone doit scanner le nouveau code.";
  } catch (e) { dire(e); }
});
$("reponse").addEventListener("submit", async (e) => {
  e.preventDefault();
  const texte = $("texte").value.trim();
  if (!texte) return;
  await demander("repondre", { texte });
  $("texte").value = "";
  await rafraichir();
});

setInterval(() => rafraichir().catch(dire), 2000);
rafraichir().catch(dire);
