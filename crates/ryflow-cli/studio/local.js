// Le Studio du site : pas de serveur. L'éditeur est le même, en WebAssembly ; les applications
// sont celles de l'atelier, gardées sur cet appareil et nulle part ailleurs.
"use strict";
{
  const GARDE = "facile:app.atelier", PRINCIPAL = "src/app.ry", PROJET = "project.ryflow";
  const NEUF = 'use ryflow/ui\n\nfn init() = {touches: 0}\n\nfn keep(etat) = etat\n\nfn act(etat action _valeur) = match action\n  "toucher" -> {..etat touches: etat.touches + 1}\n  _ -> etat\nend\n\nfn view(etat) = ui.column({gap: 16} [\n  ui.heading("Bonjour")\n  ui.glass_card({material: "liquid" padding: 16} [\n    ui.paragraph("Touché {etat.touches} fois")\n    ui.button("Toucher") |> ui.on_press("toucher")\n  ])\n])\n';
  const traduire = (code) => code.replace(/"([^"\n]*)"/g, (tout, mot) => (Object.hasOwn(window.ryflowDepart || {}, mot) ? JSON.stringify(window.ryflowDepart[mot]) : tout));
  let editeur = null, ici = null, page = null, envoyer = () => {}, version = 1, faute = "";
  const histoires = new Map();

  // --- L'éditeur ---------------------------------------------------------------
  const dit = new TextEncoder(), lit = new TextDecoder();
  const calculer = (demande) => {
    for (const octet of dit.encode(JSON.stringify(demande))) editeur.entree(octet);
    const rendu = JSON.parse(lit.decode(Uint8Array.from({ length: editeur.demander() }, (_, i) => editeur.sortie(i))));
    if ("erreur" in rendu) throw new Error(rendu.erreur);
    return rendu.ok;
  };
  // Depuis l'atelier, « Installer » passe par ici sans s'arrêter.
  const direct = new URLSearchParams(location.search).has("installer");
  const pret = fetch(new URL("editeur.wasm", document.currentScript.src))
    .then((r) => r.arrayBuffer())
    // Compilé sur place : avec l'aperçu, la page a deux moteurs, et WebKit oublie parfois d'en rendre un.
    .then((octets) => {
      try {
        return { instance: new WebAssembly.Instance(new WebAssembly.Module(octets)) };
      } catch {
        return WebAssembly.instantiate(octets);
      }
    })
    .then(({ instance }) => ((editeur = instance.exports), direct && (projet(), history.replaceState(null, "", "?id=" + ici), installer())));

  // --- Les applications ----------------------------------------------------------
  const tout = () => {
    let garde = null;
    try { garde = JSON.parse(localStorage.getItem(GARDE)); } catch {}
    return { theme: "system", projets: [], suivant: 1, ...garde };
  };
  const ecrire = (t) => {
    try {
      localStorage.setItem(GARDE, JSON.stringify(t));
    } catch {
      throw new Error("Cet appareil n'a plus la place de garder ce changement");
    }
  };
  const creer = (nom, code) => {
    const t = tout(), id = t.suivant;
    ecrire({ ...t, projets: [{ id, nom, code }, ...t.projets], suivant: id + 1 });
    return id;
  };
  const choisir = (id) => {
    ici = id;
    history.replaceState(null, "", "?id=" + id);
  };
  const projet = () => {
    const t = tout();
    let p = t.projets.find((x) => x.id === ici);
    if (!p) {
      const voulu = Number(new URLSearchParams(location.search).get("id"));
      p = t.projets.find((x) => x.id === voulu) || t.projets[0];
      if (!p) return creer(page._("Ma première application"), traduire(NEUF)), projet();
      choisir(p.id);
    }
    return p;
  };
  const changer = (fait) => {
    const t = tout();
    ecrire({ ...t, projets: t.projets.map((x) => (x.id === ici ? { ...x, ...fait } : x)) });
  };
  // Seules les lignes ajoutées changent de langue.
  const neuf = (avant, apres) => {
    const a = avant.split("\n"), b = apres.split("\n");
    let debut = 0, fin = 0;
    while (debut < a.length && a[debut] === b[debut]) debut += 1;
    while (fin < a.length - debut && a[a.length - 1 - fin] === b[b.length - 1 - fin]) fin += 1;
    return [...b.slice(0, debut), traduire(b.slice(debut, b.length - fin).join("\n")), ...b.slice(b.length - fin)].join("\n");
  };
  const histoire = () => histoires.get(ici) || histoires.set(ici, { faits: [], defaits: [] }).get(ici);
  const texte = (chemin) => (chemin === PROJET ? projet().projet || "" : projet().code);
  const poser = (nom, chemin, apres) => {
    const avant = texte(chemin), h = histoire(), dernier = h.faits.at(-1);
    if (avant === apres) return;
    if (dernier && dernier.nom === nom && nom.startsWith("Écrire")) dernier.apres = apres;
    else h.faits.push({ nom, chemin, avant, apres });
    h.faits = h.faits.slice(-200);
    h.defaits = [];
    mettre(chemin, apres);
  };
  const mettre = (chemin, contenu) => {
    changer(chemin === PROJET ? { projet: contenu } : { code: contenu });
    version += 1;
    montrer();
  };
  const fichier = (chemin) => {
    const contenu = texte(chemin), h = histoire(), noms = (l) => l.map((x) => x.nom).reverse().slice(0, 30);
    return { chemin, texte: contenu, composants: chemin === PRINCIPAL ? calculer({ quoi: "lire", texte: contenu }) : [], faits: noms(h.faits), defaits: noms(h.defaits) };
  };
  const paquet = (nom, code) => {
    const octets = dit.encode(JSON.stringify([nom, code]));
    let suite = "";
    for (const o of octets) suite += String.fromCharCode(o);
    return btoa(suite).replace(/\+/g, "-").replace(/\//g, "_").replace(/=/g, "");
  };
  // Une phrase en français, « Écrire dans … », nomme ce qui suit : la page la traduit.
  const montrer = () => {
    const p = projet();
    const programme = paquet(p.nom, calculer({ quoi: "marquer", texte: p.code, chemin: PRINCIPAL }));
    envoyer({ programme, css: calculer({ quoi: "projet", projet: p.projet || "" }).css });
  };

  async function demander(adresse, corps = {}) {
    const [chemin, question = ""] = adresse.split("?"), voulu = new URLSearchParams(question).get("chemin") || corps.chemin;
    switch (chemin) {
      case "/api/projet": {
        const p = projet();
        return { nom: p.nom || page._("Sans nom"), fichiers: [{ chemin: PRINCIPAL, taille: p.code.length, texte: true }], theme: calculer({ quoi: "projet", projet: p.projet || "" }).theme, cibles: {}, catalogue: calculer({ quoi: "catalogue" }) };
      }
      case "/api/etat": {
        const [ligne, ...raison] = faute.split("|");
        return { version, erreur: faute ? (+ligne ? `${page._("ligne")} ${ligne} : ` : "") + (raison.join("|") || page._("Ce programme ne donne pas d'écran")) : "" };
      }
      case "/api/fichier": return fichier(voulu === PROJET ? PROJET : PRINCIPAL);
      case "/api/ecrire":
        poser(`Écrire dans ${voulu}`, voulu, corps.texte);
        return fichier(voulu);
      case "/api/changer": {
        const avant = projet().code, apres = calculer({ quoi: "changer", texte: avant, geste: corps.geste });
        poser(corps.nom, PRINCIPAL, corps.geste.do === "insert" ? neuf(avant, apres) : apres);
        return fichier(PRINCIPAL);
      }
      case "/api/theme":
        poser(`Thème : ${corps.cle}`, PROJET, calculer({ quoi: "theme", projet: projet().projet || "", section: corps.section, cle: corps.cle, valeur: corps.valeur }));
        return demander("/api/projet");
      case "/api/annuler":
      case "/api/retablir": {
        const h = histoire(), arriere = chemin.endsWith("annuler"), pas = (arriere ? h.faits : h.defaits).pop();
        if (!pas) throw new Error("il n'y a plus rien à reprendre");
        (arriere ? h.defaits : h.faits).push(pas);
        mettre(pas.chemin, arriere ? pas.avant : pas.apres);
        return { ...fichier(PRINCIPAL), chemin: pas.chemin === PROJET ? PROJET : PRINCIPAL };
      }
      default: throw new Error("Cela se fait avec ryflow studio, sur un ordinateur");
    }
  }

  // Toute l'application est dans l'adresse : l'icône posée sur l'écran d'accueil la contient.
  const installer = () => {
    const x = projet(), octets = dit.encode(x.projet || "");
    let theme = "";
    for (const o of octets) theme += String.fromCharCode(o);
    theme = theme ? btoa(theme).replace(/\+/g, "-").replace(/\//g, "_").replace(/=/g, "") : "0";
    location.href = new URL(`apercu/#/app/${theme}/${paquet(x.nom || "Application", x.code)}`, location.href).href;
  };

  // --- Ce qui change dans la page --------------------------------------------------
  function brancher(p) {
    page = p;
    const { h, S, faire, recevoir, dessiner, dire, _ } = p;
    p.SECTIONS.fichiers[0] = "Applications";
    p.SECTIONS.construire[0] = "Partager";
    const ouvrir = (id) => faire(async () => {
      choisir(id);
      faute = "";
      version += 1;
      Object.assign(S, { projet: await demander("/api/projet"), chemin: PRINCIPAL, vise: -1 });
      p.$("nom").textContent = S.projet.nom;
      recevoir(await demander("/api/fichier"));
      montrer();
    });
    p.PANNEAUX.fichiers = () => {
      const nom = h("input", { "aria-label": "Nom de la nouvelle application", placeholder: "Mon application" }), actuel = h("input", { value: projet().nom, "data-cle": "nom", "aria-label": "Nom de cette application" });
      actuel.addEventListener("change", () => faire(async () => (changer({ nom: actuel.value.slice(0, 60) }), (S.projet = await demander("/api/projet")), (p.$("nom").textContent = S.projet.nom), dessiner())));
      return [
        h("h2", {}, "Sur cet appareil"),
        h("ul", { class: "fichiers" }, ...tout().projets.map((x) => h("li", {}, h("button", { "data-ici": x.id === ici, onclick: () => ouvrir(x.id) }, x.nom || "Sans nom")))),
        h("h3", {}, "Nouvelle"), h("div", { class: "ligne" }, nom, h("button", { onclick: () => ouvrir(creer(nom.value.trim().slice(0, 60) || _("Mon application"), traduire(NEUF))) }, "Créer")),
        h("h3", {}, "Son nom"), h("div", { class: "ligne" }, actuel),
        h("p", { class: "vide" }, "Ce sont les mêmes que dans l'atelier. Elles ne quittent pas cet appareil."),
        h("div", { class: "ligne" }, h("a", { href: new URL("../atelier/", location.href).pathname }, "Ouvrir l'atelier"), h("a", { href: new URL("../", location.href).pathname }, "Retour au site")),
      ];
    };
    const telecharger = (nom, contenu) => {
      const lien = h("a", { href: URL.createObjectURL(new Blob([contenu], { type: "text/plain" })), download: nom });
      lien.click();
      setTimeout(() => URL.revokeObjectURL(lien.href), 2000);
    };
    p.PANNEAUX.construire = () => {
      const x = projet(), lien = () => new URL(`../atelier/#/recevoir/${paquet(x.nom, x.code)}`, location.href).href;
      const envoyerLien = async () => {
        try {
          if (navigator.share) return await navigator.share({ title: x.nom, url: lien() });
          await navigator.clipboard.writeText(lien());
          dire("Lien copié");
        } catch (e) {
          if (e.name !== "AbortError") dire("Le lien n'a pas pu être envoyé");
        }
      };
      return [
        h("h2", {}, "Sur votre téléphone"), h("p", {}, "Une icône sur l'écran d'accueil, un plein écran, et ses données gardées : une vraie application, sans ordinateur."), h("div", { class: "ligne" }, h("button", { class: "fort", "data-cle": "installer", onclick: installer }, "Installer")),
        h("h2", {}, "Partager"), h("p", {}, "Un lien contient toute l'application : celui qui l'ouvre peut l'essayer et la garder."), h("div", { class: "ligne" }, h("button", { onclick: envoyerLien }, "Envoyer un lien")),
        h("h2", {}, "Emporter"), h("p", {}, "Ces deux fichiers, dans un projet de ryflow new, donnent le Web, Android et iOS."),
        h("div", { class: "ligne" }, h("button", { onclick: () => telecharger("app.ry", x.code) }, "app.ry"), h("button", { onclick: () => telecharger("project.ryflow", x.projet || 'format = 1\nryflow = "0.1"\n\n[app]\nid = "app.studio"\nname = "Application"\nversion = "0.1.0"\n') }, "project.ryflow")),
      ];
    };
  }

  window.ryflowLocal = {
    pret, demander, brancher, apercu: "apercu/",
    montrer(envoie) {
      envoyer = envoie;
      montrer();
    },
    faute(dite) {
      faute = dite;
    },
  };
}
