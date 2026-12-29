// Le Studio : ce que l'on fait ici change le code du projet, et rien d'autre.
"use strict";
const $ = (id) => document.getElementById(id);
// Sur le site, il n'y a pas de serveur : `local.js` répond à sa place, et garde tout sur l'appareil.
const LOCAL = window.ryflowLocal, MOTS = window.ryflowMots || {};
const reglage = document.querySelector("meta[name=ryflow]"), MOT = reglage.content, APERCU = LOCAL ? location.origin : `http://${location.hostname}:${reglage.dataset.apercu}`;
// Le mot dans la langue de la page. « Titre, ligne 4 » et « Annuler : Titre » se traduisent par morceaux.
const _ = (texte) => {
  if (MOTS[texte]) return MOTS[texte];
  const ligne = /^(.+), ligne (\d+)$/.exec(texte), deux = /^(.+?) : (.+)$/s.exec(texte);
  if (ligne) return `${_(ligne[1])}, ${_("ligne")} ${ligne[2]}`;
  return deux && MOTS[deux[1]] ? `${MOTS[deux[1]]}${document.documentElement.lang === "fr" ? " : " : ": "}${_(deux[2])}` : texte;
};
const cadre = $("apercu");
const S = { projet: null, chemin: "src/app.ry", fichier: null, vise: -1, section: "ajouter", essai: false, nuit: false, version: 0, taille: 0, tourne: false, console: "", occupe: false };

// Une balise, ses réglages et ce qu'elle contient. Jamais de HTML écrit : un nom de fichier n'est qu'un texte.
const h = (nom, reglages = {}, ...dedans) => {
  const e = document.createElement(nom);
  for (const [cle, v] of Object.entries(reglages)) {
    if (v === undefined) continue;
    if (cle.startsWith("on")) e.addEventListener(cle.slice(2), v);
    else if (cle in e && typeof v !== "string") e[cle] = v;
    else if (v !== null && v !== false) e.setAttribute(cle, v === true ? "" : ["title", "aria-label", "placeholder"].includes(cle) ? _(v) : v);
  }
  e.append(...dedans.flat().filter((x) => x !== null && x !== undefined && x !== false).map((x) => (typeof x === "string" && !["pre", "code"].includes(nom) ? _(x) : x)));
  return e;
};
let efface = 0;
const dire = (texte) => {
  $("dit").textContent = _(texte);
  $("dit").dataset.la = "";
  clearTimeout(efface);
  efface = setTimeout(() => delete $("dit").dataset.la, 2600);
};
async function demander(adresse, corps, brut) {
  if (LOCAL) return LOCAL.demander(adresse, corps);
  const r = await fetch(adresse, { method: corps === undefined ? "GET" : "POST", headers: { "x-ryflow": MOT }, body: corps === undefined ? undefined : brut ? corps : JSON.stringify(corps) });
  const lu = await r.json().catch(() => ({ erreur: "le Studio ne répond pas" }));
  if (!r.ok) throw new Error(lu.erreur);
  return lu;
}
// Un geste à la fois : le suivant lit le résultat du précédent.
let file = Promise.resolve();
const faire = (travail) => (file = file.then(travail).catch((e) => dire(e.message)));

const envoyer = (m) => cadre.contentWindow && cadre.contentWindow.postMessage(m, APERCU);
const composants = () => (S.fichier && S.fichier.composants) || [];
const choisi = () => composants()[S.vise];
const contrat = (genre) => S.projet.catalogue.find((k) => k.kind === genre);

const NOMS = {
  column: "Colonne", row: "Rangée", stack: "Superposés", grid: "Grille", scroll: "Défilement", glass_card: "Carte de verre", nav_bar: "Barre du haut", tab_bar: "Onglets", heading: "Titre",
  paragraph: "Texte", rich_text: "Texte riche", span: "Morceau", badge: "Badge", avatar: "Avatar", button: "Bouton", link: "Lien", image: "Image", video: "Vidéo", audio: "Son",
  drawing: "Dessin", field: "Champ", toggle: "Interrupteur", choice: "Choix", slider: "Réglage", progress: "Progression", chart: "Graphique", table: "Tableau",
  collection: "Collection", menu: "Menu", popover: "Bulle", list: "Liste", swipe: "Ligne à glisser", refresh: "Tirer pour actualiser", more: "Suite de la liste", toast: "Message qui passe", dialog: "Fenêtre",
};
const PROPS = {
  gap: "Espace entre", padding: "Marge intérieure", align: "Alignement", min: "Largeur minimale", material: "Matière", blur: "Flou", opacity: "Opacité", radius: "Arrondi", reflection: "Reflet",
  refraction: "Réfraction", dynamic_light: "Lumière mobile", shadow: "Ombre", noise: "Grain", text: "Texte", label: "Étiquette", title: "Titre", look: "Allure", icon: "Icône",
  compact: "Icône seule", disabled: "Éteint", to: "Adresse", source: "Fichier", description: "Description", ratio: "Proportions", poster: "Image d'attente", value: "Valeur", kind: "Sorte",
  hint: "Aide", error: "Erreur", on: "Allumé", options: "Réponses", low: "Le moins", high: "Le plus", step: "Pas", points: "Valeurs", rows: "Lignes", items: "Éléments", shapes: "Formes",
  width: "Largeur", height: "Hauteur", tone: "Ton", style: "Style", name: "Nom", animate: "Mouvement", delay: "Attendre (s)", duration: "Durée (s)", trigger: "Départ", place: "Place", max_width: "Largeur au plus", min_height: "Hauteur au moins", grow: "Prend la place",
};
const EVENEMENTS = { press: "Quand on le touche", change: "Quand il change", submit: "Quand on l'envoie", close: "Quand on la ferme" };
const COMMUNS = ["animate", "delay", "duration", "trigger"], PLACEMENT = ["place", "max_width", "min_height", "grow"];

// --- Changer -----------------------------------------------------------------

function recevoir(fichier) {
  S.fichier = fichier;
  if (S.vise >= composants().length) S.vise = -1;
  $("annuler").disabled = !fichier.faits.length;
  $("retablir").disabled = !fichier.defaits.length;
  $("annuler").title = _(fichier.faits.length ? `Annuler : ${fichier.faits[0]}` : "Annuler");
  dessiner();
}
const changer = (nom, geste, puis) => faire(async () => {
  const avant = composants().length;
  recevoir(await demander("/api/changer", { chemin: S.chemin, nom, geste }));
  if (puis) puis(composants().length - avant);
  viser(S.vise);
});
const ouvrir = (chemin) => faire(async () => {
  const lu = await demander("/api/fichier?chemin=" + encodeURIComponent(chemin));
  Object.assign(S, { chemin, vise: -1 });
  recevoir(lu);
});
const reprendre = (sens) => faire(async () => {
  const lu = await demander("/api/" + sens, {});
  S.chemin = lu.chemin;
  if (lu.texte === null) S.chemin = "src/app.ry";
  recevoir(lu.texte === null ? await demander("/api/fichier?chemin=src/app.ry") : lu);
  if (lu.chemin === "project.ryflow") S.projet = await demander("/api/projet"), dessiner();
});
function viser(rang, montrer) {
  S.vise = rang;
  envoyer({ vise: rang < 0 ? "" : `${S.chemin}:${rang}` });
  if (montrer) S.section = "reglages", panneau();
  dessiner();
}

// --- Les panneaux --------------------------------------------------------------

const SECTIONS = { ajouter: ["Ajouter", "gauche"], arbre: ["Écran", "gauche"], fichiers: ["Fichiers", "gauche"], reglages: ["Réglages", "droite"], code: ["Code", "droite"], theme: ["Thème", "droite"], construire: ["Construire", "droite"] };
const cote = { gauche: "ajouter", droite: "reglages" };
const large = matchMedia("(min-width:900px)");
function panneau() {
  cote[SECTIONS[S.section][1]] = S.section;
  $("onglets").replaceChildren(h("button", { "aria-pressed": String(S.section === ""), onclick: () => ((S.section = ""), panneau()) }, "Aperçu"),
    ...Object.entries(SECTIONS).filter(([cle]) => cle).map(([cle, [nom]]) => h("button", { "aria-pressed": String(S.section === cle), onclick: () => ((S.section = cle), panneau(), dessiner()) }, nom)));
  for (const c of ["gauche", "droite"]) $(c).toggleAttribute("data-ouvert", S.section !== "" && SECTIONS[S.section][1] === c);
  document.body.toggleAttribute("data-grand", ["code", "fichiers", "theme", "construire"].includes(S.section));
  cadrer();
}
SECTIONS[""] = ["", "aucun"];
function dessiner() {
  if (!S.projet || !S.fichier) return;
  for (const c of ["gauche", "droite"]) {
    const boite = $(c), haut = boite.scrollTop, actif = document.activeElement, tenu = boite.contains(actif) && actif.dataset.cle;
    // On n'enlève pas des mains ce que la personne est en train d'écrire.
    if (tenu && actif.matches("input:not([type=checkbox],[type=range],[type=color]),textarea") && actif.dataset.section === cote[c] + S.vise) continue;
    const choix = h("div", { class: "sections" }, ...Object.entries(SECTIONS).filter(([, v]) => v[1] === c).map(([cle, [nom]]) => h("button", { "aria-pressed": String(cote[c] === cle), onclick: () => ((cote[c] = cle), large.matches || (S.section = cle), dessiner()) }, nom)));
    boite.replaceChildren(choix, ...PANNEAUX[cote[c]]().flat().filter(Boolean));
    boite.scrollTop = haut;
    if (tenu) { const e = boite.querySelector(`[data-cle="${CSS.escape(tenu)}"]`); if (e) e.focus(); }
  }
}

const PANNEAUX = {
  ajouter() {
    const groupes = { "Mise en page": ["column", "row", "stack", "grid", "scroll", "glass_card", "list", "swipe", "refresh", "more", "toast"], Contenu: ["heading", "paragraph", "rich_text", "badge", "avatar", "image", "video", "audio", "drawing"], "À toucher": ["button", "link", "field", "toggle", "choice", "slider", "menu", "popover"], Données: ["progress", "chart", "table", "collection"], Navigation: ["nav_bar", "tab_bar", "dialog"] };
    return [h("h2", {}, "Glissez un composant dans l'aperçu, ou touchez-le"), large.matches ? null : h("p", { class: "vide" }, "Au doigt : appuyez un instant, puis glissez."), ...Object.entries(groupes).flatMap(([nom, genres]) => [h("h3", {}, nom), h("div", { class: "grille" }, ...genres.map((g) => h("button", { "data-genre": g, onpointerdown: (e) => prendre(e, g), ontouchmove: (e) => enMain && e.preventDefault(), oncontextmenu: (e) => e.preventDefault(), onclick: () => ajouter(g) }, NOMS[g])))])];
  },
  arbre() {
    if (!composants().length) return [h("p", { class: "vide" }, "Ce fichier n'a pas de composant : ouvrez src/app.ry, ou un fichier qui fait des écrans.")];
    const niveau = (c) => (c.parent === null ? 0 : 1 + niveau(composants()[c.parent]));
    return [h("h2", {}, S.chemin), h("ul", { class: "arbre" }, ...composants().map((c, i) => h("li", { style: `padding-left:${Math.min(niveau(c), 8) * 12}px` },
      h("button", { "data-vise": i === S.vise, onclick: () => viser(i, true) }, NOMS[c.kind] + (premier(c) ? ` : ${premier(c)}` : "") + (c.movable || c.parent === null ? "" : " (écrit par du code)")))))];
  },
  fichiers() {
    const nouveau = h("input", { placeholder: "src/ecrans/profil.ry", "aria-label": "Chemin du nouveau fichier" });
    const depot = h("input", { type: "file", multiple: true, hidden: true, onchange: () => [...depot.files].forEach(deposer) });
    const ligne = (f) => h("li", {}, /\.(png|jpe?g|webp|avif|gif)$/i.test(f.chemin) ? h("img", { alt: "", src: `/api/ressource?mot=${MOT}&nom=${encodeURIComponent(f.chemin)}` }) : null,
      h("button", { "data-ici": f.chemin === S.chemin, onclick: () => (f.texte ? (ouvrir(f.chemin), (S.section = "code"), (cote.droite = "code"), panneau()) : dire(`${f.chemin}, ${Math.ceil(f.taille / 1024)} Ko`)) }, f.chemin),
      f.chemin.startsWith("assets/") || (f.chemin.startsWith("src/") && f.chemin !== "src/app.ry") ? h("button", { style: "width:auto", "aria-label": `Supprimer ${f.chemin}`, onclick: () => confirm(`Supprimer ${f.chemin} ?${f.texte ? "" : " Une image supprimée ne revient pas."}`) && faire(async () => { S.projet = await demander("/api/supprimer", { chemin: f.chemin }); if (S.chemin === f.chemin) ouvrir("src/app.ry"); dessiner(); }) }, "×") : null);
    return [h("h2", {}, "Le projet"), h("ul", { class: "fichiers" }, ...S.projet.fichiers.map(ligne)),
      h("h3", {}, "Ajouter"), h("div", { class: "ligne" }, h("button", { onclick: () => depot.click() }, "Images, sons, vidéos"), depot),
      h("div", { class: "ligne" }, nouveau, h("button", { onclick: () => faire(async () => {
        const chemin = nouveau.value.trim();
        if (!chemin) return;
        if (S.projet.fichiers.some((f) => f.chemin === chemin)) throw new Error(`${chemin} existe déjà`);
        const lu = await demander("/api/ecrire", { chemin, texte: chemin.endsWith(".ry") ? "use ryflow/ui\n\nfn ecran(etat) = ui.column({gap: 16} [\n  ui.heading(\"Titre\")\n])\n" : "" });
        S.projet = await demander("/api/projet");
        S.chemin = chemin;
        recevoir(lu);
      }) }, "Créer")),
      h("h3", {}, "Historique"), S.fichier.faits.length ? h("ul", {}, ...S.fichier.faits.map((f) => h("li", {}, f))) : h("p", { class: "vide" }, "Rien n'a changé depuis l'ouverture.")];
  },
  reglages() {
    const c = choisi();
    if (!c) return [h("p", { class: "vide" }, "Touchez un composant dans l'aperçu pour le régler.")];
    const k = contrat(c.kind), props = k.props.filter((p) => !COMMUNS.includes(p.name) && !PLACEMENT.includes(p.name));
    const ici = { target: S.vise };
    return [
      h("h2", {}, `${NOMS[c.kind]}, ligne ${c.line}`),
      h("div", { class: "ligne" },
        h("button", { disabled: c.parent === null, onclick: () => viser(c.parent, true) }, "Parent"),
        h("button", { disabled: !voisin(-1), onclick: () => deplacer(-1) }, "Monter"), h("button", { disabled: !voisin(1), onclick: () => deplacer(1) }, "Descendre"),
        h("button", { disabled: !c.movable, onclick: () => changer(`Copier : ${NOMS[c.kind]}`, { do: "duplicate", ...ici }) }, "Copier"),
        h("button", { disabled: c.parent === null, onclick: () => changer("Mettre dans une carte", { do: "wrap", ...ici }) }, "Dans une carte"),
        h("button", { disabled: !c.movable, onclick: retirer }, "Retirer")),
      ...props.map((p) => champ(c, p)),
      k.events.length ? h("h3", {}, "Interactions") : null, ...k.events.map((e) => action(c, e)),
      h("h3", {}, "Place et taille"), ...k.props.filter((p) => PLACEMENT.includes(p.name)).map((p) => champ(c, p)),
      h("h3", {}, "Mouvement"), ...k.props.filter((p) => COMMUNS.includes(p.name)).map((p) => champ(c, p)),
      h("button", { onclick: () => envoyer({ rejouer: true }) }, "Rejouer"),
      h("h3", {}, "Nom"), libre("nom", "Pour les tests et les liens", suite(c, "named"), (v) => regler(c, "named", v ? JSON.stringify(v) : null, "Nommer")),
    ];
  },
  code() {
    const zone = h("textarea", { id: "code", "data-cle": "code", "data-section": "code" + S.vise, spellcheck: "false", autocapitalize: "off", autocomplete: "off", "aria-label": S.chemin });
    zone.value = S.fichier.texte ?? "";
    let attente = 0;
    const ecrire = () => { clearTimeout(attente); const texte = zone.value, chemin = S.chemin; if (texte !== S.fichier.texte) faire(async () => { recevoir(await demander("/api/ecrire", { chemin, texte })); if (chemin === "project.ryflow") S.projet = await demander("/api/projet"); }); };
    zone.addEventListener("input", () => { clearTimeout(attente); attente = setTimeout(ecrire, 700); });
    zone.addEventListener("blur", ecrire);
    zone.addEventListener("keydown", (e) => {
      if (e.key === "Tab" && !e.shiftKey) { e.preventDefault(); zone.setRangeText("  ", zone.selectionStart, zone.selectionEnd, "end"); zone.dispatchEvent(new Event("input")); }
      if (e.key === "s" && (e.ctrlKey || e.metaKey)) e.preventDefault(), ecrire();
    });
    const c = choisi();
    if (c) requestAnimationFrame(() => {
      const debut = octets(c.whole.start), fin = octets(c.whole.end);
      if (document.activeElement !== zone) zone.setSelectionRange(debut, fin);
      zone.scrollTop = Math.max(0, (c.line - 4) * parseFloat(getComputedStyle(zone).lineHeight));
    });
    return [h("h2", {}, S.chemin), zone, h("p", { class: "vide" }, "S'enregistre tout seul. Le composant choisi est sélectionné.")];
  },
  theme() {
    const t = S.projet.theme, r = (cle, valeur, section = "theme") => faire(async () => { S.projet = await demander("/api/theme", { section, cle, valeur }); S.fichier = await demander("/api/fichier?chemin=" + encodeURIComponent(S.chemin)); recevoir(S.fichier); });
    const choix = (cle, nom, mots) => h("label", { class: "reglage" }, h("span", {}, nom), h("select", { "data-cle": cle, onchange: (e) => r(cle, e.target.value || null) }, h("option", { value: "" }, "D'office"), ...mots.map(([v, n]) => h("option", { value: v, selected: t[cle] === v }, n))));
    const nombre = (cle, nom, bas, haut, office) => h("label", { class: "reglage" }, h("span", {}, nom, h("output", {}, String(t[cle] ?? office))), h("input", { type: "range", "data-cle": cle, min: String(bas), max: String(haut), value: String(t[cle] ?? office), oninput: (e) => (e.target.previousSibling.lastChild.textContent = e.target.value), onchange: (e) => r(cle, +e.target.value) }));
    const couleurs = (mode, nom, office) => [h("h3", {}, nom), ...Object.entries({ background: "Fond", surface: "Cartes", text: "Texte", muted: "Contours", accent: "Principale", on_accent: "Sur la principale" }).map(([cle, n]) => {
      const mien = t[mode] && t[mode][cle];
      return h("label", { class: "reglage" }, h("span", {}, n, mien ? h("button", { type: "button", class: "rien", onclick: (e) => (e.preventDefault(), r(cle, null, "theme." + mode)) }, "D'office") : null), h("input", { type: "color", "data-cle": mode + cle, value: mien || office[cle], onchange: (e) => r(cle, e.target.value, "theme." + mode) }));
    })];
    return [h("h2", {}, "Le thème de l'application"),
      choix("font", "Police", [["system", "Système"], ["rounded", "Arrondie"], ["serif", "À empattements"], ["mono", "Machine à écrire"]]), choix("backdrop", "Fond", [["plain", "Uni"], ["color", "Coloré"]]),
      choix("material", "Verre", ["clear", "frosted", "ultra", "liquid", "dynamic", "vibrant", "adaptive", "solid"].map((m) => [m, m])), choix("shadow", "Ombre", [["none", "Aucune"], ["soft", "Légère"], ["deep", "Profonde"]]),
      nombre("radius", "Arrondi", 0, 32, 22), nombre("text", "Taille du texte, en %", 80, 130, 100), nombre("spacing", "Espaces, en %", 50, 200, 100),
      ...couleurs("light", "Le jour", { background: "#e3ebe9", surface: "#f6faf9", text: "#04222a", muted: "#456067", accent: "#1a56d6", on_accent: "#ffffff" }), ...couleurs("dark", "La nuit", { background: "#04222a", surface: "#0c3a46", text: "#e9f5f2", muted: "#a3c0be", accent: "#8db6ff", on_accent: "#04222a" })];
  },
  construire() {
    const lancer = (quoi, nom) => h("button", { disabled: S.occupe, onclick: () => faire(async () => {
      S.occupe = true; S.console = `${nom}…`; dessiner();
      try { const r = await demander("/api/lancer", { quoi }); S.console = `${r.ok ? "✓" : "✗"} ${nom}\n\n${r.dit}`; } finally { S.occupe = false; dessiner(); }
    }) }, nom);
    const { android, ios } = S.projet.cibles;
    return [h("h2", {}, "Vérifier"), h("div", { class: "ligne" }, lancer("check", "Vérifier"), lancer("lint", "Conseils"), lancer("test", "Tests")),
      h("h2", {}, "Construire"), h("div", { class: "ligne" }, lancer("web", "Web"), android ? lancer("android", "Android") : null, ios ? lancer("ios", "iOS") : null, lancer("package", "Tout livrer")),
      android && ios ? null : h("p", { class: "vide" }, "Pour Android et iOS : `android = true` et `ios = true` sous [targets], dans project.ryflow."),
      S.console ? h("pre", { role: "log" }, S.console) : null];
  },
};

// Le code compte en octets, la page en caractères.
const octets = (n) => new TextDecoder().decode(new TextEncoder().encode(S.fichier.texte).subarray(0, n)).length;
const premier = (c) => { const a = c.arguments.find((x) => ["text", "label", "title", "name", "description"].includes(x.prop)); return a ? (a.text ?? a.code).slice(0, 40) : ""; };
const suite = (c, nom) => { const r = c.rest.find((x) => x.name === nom); return r && { code: r.code || "true", text: r.text }; };
const valeur = (c, p) => { const a = c.arguments.find((x) => x.prop === p.name); return a ? { code: a.code, text: a.text } : suite(c, p.name); };
const regler = (c, prop, value, nom = PROPS[prop] || prop) => changer(`${nom} : ${NOMS[c.kind]}`, { do: "set", target: S.vise, prop, value });

function libre(cle, nom, v, mettre) {
  const e = h("input", { "data-cle": cle, "data-section": "reglages" + S.vise, value: v ? v.text ?? v.code : "" });
  e.addEventListener("change", () => mettre(e.value));
  return h("label", { class: "reglage" }, h("span", {}, nom), e);
}
function champ(c, p) {
  const v = valeur(c, p), m = p.more, nom = PROPS[p.name] || p.name, cle = "p-" + p.name;
  const simple = !v || v.text !== null || /^-?[\d.]+$|^(true|false)$/.test(v.code);
  const oter = v && !p.required ? h("button", { type: "button", class: "rien", onclick: (e) => (e.preventDefault(), regler(c, p.name, null)) }, "Enlever") : null;
  const autour = (e, sortie) => h("label", { class: "reglage" }, h("span", {}, nom, sortie || null, oter), e);
  const commun = { "data-cle": cle, "data-section": "reglages" + S.vise };
  // Calculé par le code, ou une liste : il se change tel qu'il est écrit.
  if (!simple || p.shape === "code") {
    const e = h("textarea", { ...commun, rows: "2", spellcheck: "false" });
    e.value = v ? v.code : "";
    e.addEventListener("change", () => regler(c, p.name, e.value.replace(/\s*\n\s*/g, " ").trim() || null));
    return autour(e);
  }
  if (p.shape === "bool") return autour(h("input", { ...commun, type: "checkbox", checked: Boolean(v && v.code !== "false"), onchange: (e) => regler(c, p.name, p.required || !["compact", "disabled", "grow"].includes(p.name) ? String(e.target.checked) : e.target.checked ? "true" : null) }));
  if (p.shape === "choice") return autour(h("select", { ...commun, onchange: (e) => regler(c, p.name, e.target.value ? JSON.stringify(e.target.value) : null) }, h("option", { value: "" }, "D'office"), ...m.words.map((w) => h("option", { value: w, selected: Boolean(v && v.text === w) }, w))));
  if (p.shape === "number") {
    const [bas, haut] = { gap: [0, 64], padding: [0, 64], radius: [0, 60], blur: [0, 60], opacity: [0, 1], min: [60, 400], delay: [0, 3], duration: [0.05, 4], max_width: [40, 1200], min_height: [0, 800], value: c.kind === "progress" ? [0, 1] : null }[p.name] || [];
    if (haut === undefined) return autour(h("input", { ...commun, type: "number", step: "any", value: v ? v.code : "", onchange: (e) => regler(c, p.name, e.target.value || null) }));
    const sortie = h("output", {}, v ? v.code : "d'office");
    return autour(h("input", { ...commun, type: "range", min: String(bas), max: String(haut), step: haut <= 4 ? "0.05" : "1", value: v ? v.code : String(bas), oninput: (e) => (sortie.textContent = e.target.value), onchange: (e) => regler(c, p.name, e.target.value) }), sortie);
  }
  const long = p.shape === "text" && m.max > 1000, e = h(long ? "textarea" : "input", { ...commun, rows: "3", maxlength: m.max ? String(m.max) : undefined, list: p.shape !== "text" ? "ressources" : undefined });
  e.value = v ? v.text : "";
  let attente = 0;
  const mettre = () => { clearTimeout(attente); if (e.value === (v ? v.text : "") || (p.required && !m.empty && !e.value.trim())) return; v ? (v.text = e.value) : 0; e.value || p.required ? changer(`${nom} : ${NOMS[c.kind]}`, { do: "text", target: S.vise, prop: p.name, value: e.value }) : regler(c, p.name, null); };
  e.addEventListener("input", () => { clearTimeout(attente); attente = setTimeout(mettre, 500); });
  e.addEventListener("change", mettre);
  return h("div", {}, autour(e), p.shape !== "text" ? h("datalist", { id: "ressources" }, ...S.projet.fichiers.filter((f) => f.chemin.startsWith("assets/")).map((f) => h("option", { value: f.chemin }))) : null);
}
function action(c, evenement) {
  const v = suite(c, "on_" + evenement), nom = v && v.text;
  const la = nom && S.fichier.texte.includes(JSON.stringify(nom) + " ->");
  return h("div", {}, libre("e-" + evenement, `${EVENEMENTS[evenement]}, l'action`, v, (texte) => regler(c, "on_" + evenement, !texte ? null : /^[\w-]+$/.test(texte) ? JSON.stringify(texte) : texte, EVENEMENTS[evenement])),
    nom && !la ? h("button", { onclick: () => ecrireAction(nom) }, `Écrire « ${nom} » dans act`) : null);
}
// Une branche de plus dans `act`, qui ne change rien encore : à compléter dans le code.
const ecrireAction = (nom) => faire(async () => {
  const app = await demander("/api/fichier?chemin=src/app.ry"), lignes = app.texte.split("\n"), debut = lignes.findIndex((l) => /^fn act\(.*= match \w+\s*$/.test(l));
  if (debut < 0) throw new Error("`act` n'est pas écrite avec `match action` : ajoutez cette action dans le code");
  const etat = /^fn act\((\w+)/.exec(lignes[debut])[1];
  lignes.splice(debut + 1, 0, `  ${JSON.stringify(nom)} -> ${etat}`);
  S.chemin = "src/app.ry";
  recevoir(await demander("/api/ecrire", { chemin: "src/app.ry", texte: lignes.join("\n") }));
  dire(`« ${nom} » est dans act : écrivez ce qu'elle change dans le code`);
});

// --- Déplacer et ajouter ---------------------------------------------------------

const freres = () => { const c = choisi(); return composants().map((x, i) => [x, i]).filter(([x]) => c && x.parent === c.parent && x.movable).map(([, i]) => i); };
const voisin = (sens) => { const c = choisi(); if (!c || !c.movable) return false; const f = freres(); return f[f.indexOf(S.vise) + sens] !== undefined; };
const deplacer = (sens) => { const f = freres(), vers = f[f.indexOf(S.vise) + sens], debut = choisi().whole.start; changer(`Déplacer : ${NOMS[choisi().kind]}`, { do: "move", target: S.vise, at: { target: vers, side: sens < 0 ? "before" : "after" } }, () => retrouver(debut, sens)); };
// Après un déplacement, le composant a un autre rang : on suit son genre, dans le même sens.
const retrouver = (debut, sens) => { const f = composants(), genre = genreVise; const proches = f.map((c, i) => [c, i]).filter(([c]) => c.kind === genre && (sens < 0 ? c.whole.start <= debut : c.whole.start >= debut)); const pris = sens < 0 ? proches.at(-1) : proches[0]; if (pris) S.vise = pris[1]; };
let genreVise = "";
const retirer = () => { const c = choisi(); if (c && c.movable) changer(`Retirer : ${NOMS[c.kind]}`, { do: "remove", target: S.vise }, () => (S.vise = -1)); };
function ajouter(genre) {
  if (glisseFini) return void (glisseFini = false);
  const c = choisi(), racine = composants().findIndex((x) => x.children);
  const at = c && c.children ? { target: S.vise, side: "inside" } : c && c.movable ? { target: S.vise, side: "after" } : racine >= 0 ? { target: racine, side: "inside" } : null;
  if (!at) return dire("Il n'y a pas d'écran où le poser : ouvrez src/app.ry");
  changer(`Ajouter : ${NOMS[genre]}`, { do: "insert", kind: genre, at }, () => { const p = at.side === "inside" ? composants().map((x, i) => [x, i]).filter(([x]) => x.parent === at.target && x.kind === genre).at(-1) : null; if (p) S.vise = p[1]; });
}
let glisseFini = false, tenu = null, enMain = false;
function prendre(e, genre) {
  if (!e.isPrimary || e.button) return;
  const bouton = e.currentTarget, fantome = h("div", { class: "fantome" }, NOMS[genre]);
  tenu = null;
  const debut = [e.clientX, e.clientY];
  let parti = false;
  glisseFini = false;
  // Au doigt, il faut appuyer un instant : sinon, on fait défiler la liste.
  enMain = e.pointerType === "mouse";
  const appui = enMain ? 0 : setTimeout(() => ((enMain = true), (bouton.dataset.tenu = ""), navigator.vibrate && navigator.vibrate(10)), 280);
  bouton.setPointerCapture(e.pointerId);
  const bouge = (m) => {
    if (!enMain) return;
    if (!parti && Math.hypot(m.clientX - debut[0], m.clientY - debut[1]) < 8) return;
    if (!parti) (parti = true), document.body.append(fantome), ($("voile").hidden = false);
    fantome.style.left = m.clientX + "px"; fantome.style.top = m.clientY + "px";
    const b = cadre.getBoundingClientRect(), zoom = b.width / cadre.offsetWidth, x = (m.clientX - b.left) / zoom, y = (m.clientY - b.top) / zoom;
    if (x > 0 && y > 0 && x < cadre.offsetWidth && y < cadre.offsetHeight) envoyer({ survol: [x, y] });
    else (tenu = null), envoyer({ fini: true });
  };
  const fin = (m) => {
    for (const [n, f] of [["pointermove", bouge], ["pointerup", fin], ["pointercancel", fin]]) bouton.removeEventListener(n, f);
    clearTimeout(appui);
    enMain = false;
    delete bouton.dataset.tenu;
    fantome.remove(); $("voile").hidden = true; envoyer({ fini: true });
    if (!parti) return;
    glisseFini = true;
    setTimeout(() => (glisseFini = false), 60);
    if (m.type === "pointerup" && tenu) { const l = tenu; vers(l.source, (rang) => changer(`Ajouter : ${NOMS[genre]}`, { do: "insert", kind: genre, at: { target: rang, side: l.side } })); }
  };
  for (const [n, f] of [["pointermove", bouge], ["pointerup", fin], ["pointercancel", fin]]) bouton.addEventListener(n, f);
}
// `src/app.ry:4` : le fichier, puis le rang du composant.
function vers(source, puis) {
  const at = source.lastIndexOf(":"), chemin = source.slice(0, at), rang = +source.slice(at + 1);
  if (chemin === S.chemin) return puis(rang);
  faire(async () => { const lu = await demander("/api/fichier?chemin=" + encodeURIComponent(chemin)); Object.assign(S, { chemin, vise: -1 }); recevoir(lu); });
  faire(async () => void puis(rang));
}

addEventListener("message", (e) => {
  if (e.source !== cadre.contentWindow || !e.data || !e.data.ryflow) return;
  const m = e.data;
  if (m.pret && LOCAL) LOCAL.montrer(envoyer);
  if ("faute" in m && LOCAL) LOCAL.faute(m.faute);
  if (m.pret) envoyer({ essai: S.essai, vise: S.vise < 0 ? "" : `${S.chemin}:${S.vise}`, theme: S.nuit ? "dark" : "light" });
  if (m.choisi) vers(m.choisi, (rang) => { if (large.matches) cote.droite = cote.droite === "code" ? "code" : "reglages"; viser(rang, !large.matches || cote.droite !== "code"); });
  if ("lieu" in m) tenu = m.lieu;
  if (m.deplace) {
    if (m.deplace.split(":")[0] !== m.vers.split(":")[0]) return dire("Un composant se déplace dans son fichier");
    vers(m.deplace, (rang) => changer(`Déplacer : ${NOMS[composants()[rang].kind]}`, { do: "move", target: rang, at: { target: +m.vers.slice(m.vers.lastIndexOf(":") + 1), side: m.side } }, () => (S.vise = -1)));
  }
  if (m.touche) touche({ key: m.touche, ctrlKey: m.ctrl, shiftKey: m.maj, preventDefault() {}, target: document.body });
  if (m.erreur) dire(`Dans l'application : ${m.erreur}`);
});
function touche(e) {
  const ecrit = e.target.matches && e.target.matches("input,textarea,select");
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z" && !ecrit) return e.preventDefault(), reprendre(e.shiftKey ? "retablir" : "annuler");
  if (ecrit || S.vise < 0) return;
  if (e.key === "Delete" || e.key === "Backspace") e.preventDefault(), retirer();
  if (e.key === "Escape") viser(-1);
  if (e.altKey && e.key === "ArrowUp" && voisin(-1)) e.preventDefault(), deplacer(-1);
  if (e.altKey && e.key === "ArrowDown" && voisin(1)) e.preventDefault(), deplacer(1);
}
addEventListener("keydown", touche);

const deposer = (fichier) => faire(async () => { S.projet = await demander("/api/deposer?nom=" + encodeURIComponent(fichier.name), fichier, true); dire(`${fichier.name} est dans assets/`); dessiner(); });
addEventListener("dragover", (e) => e.preventDefault());
addEventListener("drop", (e) => (e.preventDefault(), [...e.dataTransfer.files].forEach(deposer)));

// --- L'aperçu ------------------------------------------------------------------

const TAILLES = [["Téléphone", 375, 700], ["Grand téléphone", 430, 900], ["Petit téléphone", 320, 568], ["Tablette", 820, 1100], ["Ordinateur", 1280, 800]];
function cadrer() {
  const [, l, a] = TAILLES[S.taille], [w, ht] = S.tourne ? [a, l] : [l, a], toile = $("toile"), place = toile.clientWidth - 24;
  if (place <= 0) return;
  const zoom = Math.min(1, place / w);
  Object.assign($("cadre").style, { width: w + "px", height: ht + "px", transform: `scale(${zoom})`, marginLeft: Math.max(0, (place - w * zoom) / 2) + "px", marginBottom: -ht * (1 - zoom) + "px", marginRight: -w * (1 - zoom) + "px" });
}
$("taille").append(...TAILLES.map(([nom], i) => h("option", { value: String(i) }, nom)));
$("taille").onchange = (e) => ((S.taille = +e.target.value), cadrer());
$("tourner").onclick = () => ((S.tourne = !S.tourne), cadrer());
$("nuit").onclick = () => { S.nuit = !S.nuit; $("nuit").setAttribute("aria-pressed", S.nuit); envoyer({ theme: S.nuit ? "dark" : "light" }); };
$("mode").onclick = () => { S.essai = !S.essai; $("mode").setAttribute("aria-pressed", S.essai); envoyer({ essai: S.essai }); dire(S.essai ? "Vous vous servez de l'application" : "Vous la modifiez"); };
$("annuler").onclick = () => reprendre("annuler");
$("retablir").onclick = () => reprendre("retablir");
addEventListener("resize", cadrer);
large.addEventListener("change", () => (panneau(), dessiner()));

async function suivre() {
  try {
    const e = await demander("/api/etat"), faute = $("faute");
    if (faute.textContent !== e.erreur) (faute.textContent = e.erreur), (faute.hidden = !e.erreur);
    if (e.version && !S.version) cadre.src = LOCAL ? LOCAL.apercu : APERCU + "/";
    if (e.version !== S.version) (S.version = e.version), setTimeout(() => envoyer({ vise: S.vise < 0 ? "" : `${S.chemin}:${S.vise}` }), 400);
  } catch {}
  setTimeout(suivre, 200);
}
for (const e of document.querySelectorAll("header button,select,section,nav,iframe")) {
  if (!e.children.length && e.textContent.trim()) e.textContent = _(e.textContent.trim());
  for (const nom of ["title", "aria-label"]) if (e.hasAttribute(nom)) e.setAttribute(nom, _(e.getAttribute(nom)));
}
if (LOCAL) LOCAL.brancher({ S, SECTIONS, PANNEAUX, h, _, $, faire, dire, demander, recevoir, dessiner, envoyer });
faire(async () => {
  if (LOCAL) await LOCAL.pret;
  S.projet = await demander("/api/projet");
  document.title = `${S.projet.nom} — Studio`;
  $("nom").textContent = S.projet.nom;
  const lu = await demander("/api/fichier?chemin=src/app.ry");
  panneau();
  recevoir(lu);
  suivre();
});
// Le genre du composant choisi, pour le suivre quand il change de rang.
setInterval(() => { const c = choisi(); if (c) genreVise = c.kind; }, 100);
