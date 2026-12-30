// Les parties des pages qui n'ont besoin ni d'un navigateur ni de l'application : node --test vigie/pages.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { creerBulle } from "../pages/js/bulle.js";
import { creerCaresse } from "../pages/js/caresse.js";
import { morceaux } from "../pages/js/courbes.js";
import { lisser } from "../pages/js/danse.js";
import { debit, degres, ghz, go, goSur, insecable } from "../pages/js/format.js";
import { humeurDe } from "../pages/js/humeurs.js";
import { boucheA, paroles, syllabes } from "../pages/js/sons.js";

test("les valeurs s'écrivent en français", () => {
  const lus = [degres(58.4), degres(null), ghz(4250), go(7.25), go(931), goSur(11.8, 32), goSur(null, 32), debit(2048), debit(3 * 1024 ** 2)];
  assert.deepEqual(lus.map((t) => t.replaceAll("\u00a0", " ")), ["58 °C", "—", "4,3 GHz", "7,3 Go", "931 Go", "11,8 / 32,0 Go", "—", "2 Ko/s", "3,0 Mo/s"]);
  assert.equal(insecable("Ça va ? 12 Go !"), "Ça va\u00a0? 12\u00a0Go\u00a0!");
});

test("une caresse est un aller-retour, pas un passage", () => {
  const passer = (positions) => { const caresse = creerCaresse(); return positions.map((x, i) => caresse(x, 0, i * 100)); };
  assert.ok(!passer([0, 20, 40, 60, 80]).includes(true));
  assert.ok(passer([0, 20, 0, 20]).includes(true));
  assert.ok(!passer([0, 3, 0, 3, 0, 3]).includes(true));         // la main tremble
  // Tant qu'elle dure, une réaction toutes les 3 secondes
  const longue = passer(Array.from({ length: 60 }, (_, i) => (i % 2) * 20));
  assert.equal(longue.filter(Boolean).length, 2);
});

test("la voix suit les syllabes", () => {
  assert.deepEqual(syllabes("Coucou, ça va ?"), ["cou", "cou", ",", "ca", "va", ","]);
  assert.deepEqual(syllabes("12 °C"), ["te", "te"]);
  assert.equal(syllabes("la ".repeat(100)).length, 36);
});

test("la bouche suit la voix", () => {
  const phrase = paroles("Oui, la !"), a = (t) => boucheA(phrase, t);
  assert.deepEqual(phrase.dites.map((d) => d.voyelle), ["o", "a"]);
  assert.equal(a(-0.01), null);                                  // le signal sonne d'abord
  assert.deepEqual(a(0.01), { voyelle: "o" });
  assert.deepEqual(a(0.08), { voyelle: null });                  // elle se referme un peu entre deux syllabes
  assert.deepEqual(a(0.15), { voyelle: null });                  // la virgule
  assert.deepEqual(a(phrase.dites[1].debut + 0.01), { voyelle: "a" });
  assert.equal(a(phrase.duree), null);
  assert.equal(boucheA(paroles("… !"), 0), null);
});

test("la danse suit l'horloge du son, sans ses à-coups", () => {
  let t = 100, saut = 0;
  const son = () => Math.floor((t - 100) / 0.03) * 0.03 + saut, heure = lisser(() => (t < 101 ? null : son()), () => t);
  assert.equal(heure(), null);                                   // le son n'a pas commencé
  let avant = null, pire = 0;
  for (t = 101; t < 110; t += 1 / 60) { const h = heure(); if (t > 103) pire = Math.max(pire, Math.abs(h - avant - 1 / 60)); avant = h; }
  assert.ok(pire < 0.003 && Math.abs(avant - son()) < 0.04, `${pire}`);
  saut = 5;                                                      // un vrai décalage se rattrape d'un coup
  assert.ok(Math.abs(heure() - son()) < 0.01);
});

test("une veille du PC coupe la courbe", () => {
  const points = [{ t: 0, a: 1 }, { t: 2, a: 2 }, { t: 4 }, { t: 6, a: 3 }, { t: 100, a: 4 }];
  assert.deepEqual(morceaux(points, "a", 6).map((m) => m.map((p) => p.a)), [[1, 2], [3], [4]]);
});

test("l'humeur dit si c'est la chaleur ou la place", () => {
  const etat = (mesure) => ({ etat: "alerte", problemes: [{ mesure, niveau: 2 }], mesures: { cpu_charge: 40, gpu_charge: 90 }, chaleur: 2, personnage: "miku" });
  const chaud = humeurDe(etat("gpu_point_chaud")), plein = humeurDe(etat("disque_espace"));
  assert.deepEqual([chaud.cause, chaud.chaleur, chaud.energie], ["chaleur", 4, 0.9]);
  assert.deepEqual([plein.cause, plein.chaleur], ["place", 2]);
});

test("dans la bulle, le plus important passe devant", () => {
  const elements = {};
  globalThis.document = { getElementById: (id) => (elements[id] ??= { style: {}, offsetTop: 10 }) };
  const bulle = creerBulle(), etat = { phrase: "Tout va bien.", mesures: {} };
  const lire = (erreur = null) => { bulle.afficher(etat, etat.phrase, erreur); return elements.bulle.hidden ? null : elements.phrase.textContent; };
  assert.equal(lire(), null);
  bulle.survol = true;
  assert.equal(lire(), "Tout va bien.");
  bulle.dire("calin", "Hihi", 1000);
  assert.equal(lire(), "Hihi");
  bulle.dire("annonce", "Les pâtes", 1000);
  bulle.dire("excuse", "Oups", 1000);
  assert.equal(lire(), "Les pâtes");
  assert.equal(lire("config.toml"), "config.toml");
  bulle.taire("annonce");
  assert.equal(lire(), "Oups");
  bulle.dire("excuse", "Déjà dit", -1);                          // son temps est passé
  assert.equal(lire(), "Hihi");
});

test("un message du téléphone propose de répondre", () => {
  const elements = {};
  globalThis.document = { getElementById: (id) => (elements[id] ??= { style: {}, offsetTop: 10 }) };
  const bulle = creerBulle(), etat = { phrase: "Tout va bien.", mesures: {}, releve: {} };
  const lire = (erreur = null) => { bulle.afficher(etat, etat.phrase, erreur); return [elements.phrase.textContent, !elements.reponses.hidden, !elements.resume.hidden]; };
  bulle.survol = true;
  bulle.dire("excuse", "Oups", 1000);
  assert.deepEqual(lire(), ["Oups", false, true]);
  bulle.dire("annonce", "À table", 1000, true);
  assert.deepEqual(lire(), ["À table", true, false]);
  assert.deepEqual(lire("config.toml"), ["config.toml", false, true]);
  bulle.taire("annonce");
  assert.deepEqual(lire(), ["Oups", false, true]);
});
