// Ajouté par `ryflow dev` : ce que l'application a reçu, son état, son écran et sa vitesse.
// Rien de ceci n'existe dans la version publiée.
{
  const ETAT = "facile:ryflow:dev";
  const journal = [], erreurs = [], images = [];
  let ouvert = false, onglet = "journal", vise = null, dernier = "", envoi = 0;

  // --- Écouter ---------------------------------------------------------------

  // Le programme dit chaque message et l'état qui suit ; ils viennent ici plutôt que dans la console.
  const dire = console.log.bind(console);
  console.log = (...mots) => {
    const autres = String(mots[0]).split("\n").filter((ligne) => {
      const message = /^message : (.*)$/.exec(ligne);
      if (message) journal.push({ quoi: message[1], quand: new Date(), ms: 0, etat: null });
      return !message && !ligne.startsWith("état : ");
    });
    if (mots.length > 1 || autres.length) dire(...(mots.length > 1 ? mots : [autres.join("\n")]));
  };
  const crier = console.error.bind(console);
  console.error = (...mots) => {
    noter(mots.map((m) => (m && m.message) || String(m)).join(" "));
    crier(...mots);
  };
  const noter = (texte) => {
    erreurs.push({ texte, quand: new Date() });
    if (erreurs.length > 50) erreurs.shift();
    montrer();
  };
  addEventListener("error", (e) => noter(`${e.message} (${(e.filename || "").split("/").pop()}:${e.lineno})`));
  addEventListener("unhandledrejection", (e) => noter(String((e.reason && e.reason.message) || e.reason)));
  addEventListener("securitypolicyviolation", (e) => noter(`Refusé par les règles de la page : ${e.blockedURI} (${e.violatedDirective})`));

  const etat = () => {
    try { return JSON.parse(sessionStorage.getItem(ETAT)); } catch { return null; }
  };
  // Chaque passage par le programme : combien de temps, et ce que l'état est devenu.
  const suivre = (ile) => {
    if (!ile || ile.suivie) return;
    ile.suivie = true;
    for (const nom of ["event", "callback"]) {
      const avant = ile[nom];
      ile[nom] = function (...mots) {
        const debut = performance.now(), n = journal.length;
        const rendu = avant.apply(this, mots);
        const ms = performance.now() - debut;
        for (const fait of journal.slice(n)) Object.assign(fait, { ms, etat: sessionStorage.getItem(ETAT) });
        if (journal.length > 200) journal.splice(0, journal.length - 200);
        if (journal.length !== n) montrer(), garder();
        return rendu;
      };
    }
  };
  // Le journal va dans le projet : `ryflow run` le donne aux outils de diagnostic.
  const garder = () => {
    clearTimeout(envoi);
    envoi = setTimeout(() => {
      const faits = journal.map((f) => ({ action: f.quoi, ms: +f.ms.toFixed(2), quand: f.quand.toISOString() }));
      fetch("/_ryflow_journal", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(faits) }).catch(() => {});
    }, 800);
  };

  // --- La vitesse ------------------------------------------------------------

  let avant = 0, longs = 0;
  requestAnimationFrame(function image(heure) {
    if (avant) images.push(heure - avant);
    if (images.length > 120) images.shift();
    avant = heure;
    if (ouvert && onglet === "vitesse") graphe();
    // Fermé, il ne regarde qu'une fois par seconde : il ne doit rien coûter.
    if (ouvert) requestAnimationFrame(image);
    else setTimeout(() => ((avant = 0), requestAnimationFrame(image)), 1000);
  });
  try {
    new PerformanceObserver((liste) => (longs += liste.getEntries().length)).observe({ type: "longtask", buffered: true });
  } catch {}
  const rang = (liste, part) => [...liste].sort((a, b) => a - b)[Math.min(liste.length - 1, Math.floor(liste.length * part))] || 0;

  // Fait défiler la page, avec le verre puis sans lui : ce que coûtent ses effets, ici.
  const mesurer = async (bouton) => {
    bouton.disabled = true;
    const racine = document.documentElement, voulu = racine.getAttribute("data-glass"), place = scrollY;
    const tour = () =>
      new Promise((fin) => {
        const temps = [];
        let n = 0, ici = 0;
        requestAnimationFrame(function pas(heure) {
          if (ici) temps.push(heure - ici);
          ici = heure;
          scrollTo(0, (Math.sin(n / 12) + 1) * Math.max(0, racine.scrollHeight - innerHeight) / 2);
          if (++n < 90) requestAnimationFrame(pas);
          else fin(temps);
        });
      });
    const avec = await tour();
    racine.setAttribute("data-glass", "false");
    await new Promise((f) => setTimeout(f, 300));
    const sans = await tour();
    if (voulu === null) racine.removeAttribute("data-glass");
    else racine.setAttribute("data-glass", voulu);
    scrollTo(0, place);
    dernier = `En défilant, par image (95 % sont plus rapides) : ${rang(avec, 0.95).toFixed(1)} ms avec le verre, ${rang(sans, 0.95).toFixed(1)} ms sans lui.`;
    montrer();
  };

  // --- Montrer ---------------------------------------------------------------

  const hote = document.createElement("ryflow-outils"), fond = hote.attachShadow({ mode: "open" });
  const neuf = (nom, reglages = {}, ...dedans) => {
    const e = Object.assign(document.createElement(nom), reglages);
    e.append(...dedans);
    return e;
  };
  const style = neuf("style", { textContent: `
:host{all:initial;position:fixed;inset:auto 0 0 0;z-index:2147483000;font:14px/1.45 system-ui,sans-serif;color:#e9f5f2;pointer-events:none}
*{box-sizing:border-box}
button{font:inherit;color:inherit;min-height:36px;padding:.3rem .7rem;border:1px solid #3d6470;border-radius:9px;background:#0c3a46;cursor:pointer}
button:focus-visible,textarea:focus-visible{outline:3px solid #8db6ff;outline-offset:2px}
.ouvrir{position:absolute;right:max(10px,env(safe-area-inset-right));bottom:calc(10px + env(safe-area-inset-bottom));pointer-events:auto;border-radius:20px;box-shadow:0 2px 12px #0006}
.ouvrir[data-faute]{border-color:#ff9d8a}
.panneau{pointer-events:auto;height:min(62vh,480px);display:flex;flex-direction:column;background:#04222a;border-top:1px solid #3d6470;box-shadow:0 -6px 30px #0007;padding-bottom:env(safe-area-inset-bottom)}
nav{display:flex;gap:6px;padding:8px;overflow-x:auto;border-bottom:1px solid #1c4552}
nav button{white-space:nowrap}nav button[aria-pressed=true]{background:#8db6ff;color:#04222a;border-color:#8db6ff}
.corps{flex:1;overflow:auto;padding:8px 12px;overscroll-behavior:contain}
ol{list-style:none;margin:0;padding:0}li{display:flex;gap:8px;align-items:center;padding:6px 0;border-bottom:1px solid #12343e}
code,pre,textarea{font:12px/1.5 ui-monospace,monospace;overflow-wrap:anywhere;white-space:pre-wrap;margin:0}li code{flex:1;min-width:0}
small{color:#a3c0be;white-space:nowrap}textarea{width:100%;height:calc(100% - 52px);background:#0c3a46;color:inherit;border:1px solid #3d6470;border-radius:9px;padding:8px}
canvas{width:100%;height:90px;background:#0c3a46;border-radius:9px;display:block}p{margin:.5rem 0}.vide{color:#a3c0be}` });

  const cadre = neuf("div"), viseur = neuf("div", { style: "position:fixed;pointer-events:none;border:2px solid #8db6ff;background:#8db6ff33;border-radius:4px;display:none" });
  fond.append(style, viseur, cadre);
  const heure = (d) => d.toTimeString().slice(0, 8);

  // Remet l'application dans un état d'avant, sans rien relancer d'autre.
  const revenir = (texte) => {
    sessionStorage.setItem(ETAT, texte);
    window.ryflowChanger();
  };
  const PAGES = {
    journal() {
      if (!journal.length) return [neuf("p", { className: "vide" }, "Touchez l'application : chaque action s'écrira ici.")];
      return [neuf("ol", {}, ...journal.slice(-80).reverse().map((f) =>
        neuf("li", {}, neuf("small", {}, heure(f.quand)), neuf("code", {}, f.quoi), neuf("small", {}, `${f.ms.toFixed(1)} ms`),
          ...(f.etat ? [neuf("button", { title: "Remettre l'état d'après cette action", onclick: () => revenir(f.etat) }, "Y revenir")] : []))))];
    },
    état() {
      const texte = etat();
      if (!texte) return [neuf("p", { className: "vide" }, "L'état s'écrira ici à la première action. Il ne contient que ce que le JSON rend tel quel.")];
      const zone = neuf("textarea", { value: JSON.stringify(texte, null, 2), spellcheck: false, ariaLabel: "L'état, en JSON" });
      return [zone, neuf("p", {}, neuf("button", { onclick: () => {
        try { revenir(JSON.stringify(JSON.parse(zone.value))); } catch (e) { alert("Ce JSON ne se lit pas : " + e.message); }
      } }, "Essayer cet état"))];
    },
    écran() {
      const ile = document.querySelector("facile-island") || document.querySelector("main"), lignes = [];
      const lire = (e, n) => {
        if (lignes.length > 400) return;
        const b = e.getBoundingClientRect(), texte = [...e.childNodes].filter((c) => c.nodeType === 3).map((c) => c.data.trim()).join(" ").slice(0, 40);
        const nom = e.tagName.toLowerCase() + (e.id ? "#" + e.id : "") + (e.className && e.className.trim ? "." + e.className.trim().split(/\s+/).join(".") : "");
        lignes.push(neuf("li", { style: `padding-left:${n * 10}px` }, neuf("code", {}, nom + (texte ? ` « ${texte} »` : "")), neuf("small", {}, `${Math.round(b.width)} × ${Math.round(b.height)}`),
          neuf("button", { onclick: () => ((vise = vise === e ? null : e), viser(true)) }, "Voir")));
        for (const c of e.children) lire(c, n + 1);
      };
      for (const e of ile.children) lire(e, 0);
      return [neuf("ol", {}, ...lignes)];
    },
    vitesse() {
      const actions = journal.slice(-60).map((f) => f.ms), dom = document.querySelectorAll("main *").length;
      return [
        neuf("canvas", { width: 600, height: 180, ariaLabel: "La durée des dernières images" }),
        neuf("p", { className: "images" }),
        neuf("p", {}, actions.length ? `Actions : ${rang(actions, 0.5).toFixed(1)} ms d'habitude, ${rang(actions, 0.95).toFixed(1)} ms au pire (objectif : 8 ms).` : "Aucune action pour l'instant."),
        neuf("p", {}, `${dom} éléments, ${document.querySelectorAll(".r-glass").length} verre(s), ${longs} blocage(s) de plus de 50 ms depuis l'ouverture.`),
        neuf("p", {}, neuf("button", { onclick: (e) => mesurer(e.target) }, "Mesurer ce que coûte le verre")),
        neuf("p", { role: "status" }, dernier),
      ];
    },
    erreurs() {
      if (!erreurs.length) return [neuf("p", { className: "vide" }, "Aucune erreur.")];
      return [neuf("ol", {}, ...[...erreurs].reverse().map((e) => neuf("li", {}, neuf("small", {}, heure(e.quand)), neuf("code", {}, e.texte))))];
    },
  };
  function graphe() {
    const toile = fond.querySelector("canvas"), texte = fond.querySelector(".images");
    if (!toile) return;
    const c = toile.getContext("2d"), l = toile.width / 120;
    c.clearRect(0, 0, toile.width, toile.height);
    images.forEach((ms, i) => {
      c.fillStyle = ms > 34 ? "#ff9d8a" : ms > 18 ? "#ffd38a" : "#7be3b4";
      const h = Math.min(toile.height, (ms / 50) * toile.height);
      c.fillRect(i * l, toile.height - h, l - 1, h);
    });
    texte.textContent = `Images : ${rang(images, 0.5).toFixed(1)} ms d'habitude, ${rang(images, 0.95).toFixed(1)} ms au pire. À 60 par seconde, chacune a 16,7 ms.`;
  }
  function viser(aller) {
    const la = vise && vise.isConnected && ouvert;
    viseur.style.display = la ? "" : "none";
    if (!la) return;
    if (aller) vise.scrollIntoView({ block: "nearest" });
    const b = vise.getBoundingClientRect();
    Object.assign(viseur.style, { left: b.left + "px", top: b.top + "px", width: b.width + "px", height: b.height + "px" });
  }
  function montrer() {
    // Écrire dans l'état ne doit pas être coupé par une action.
    if (ouvert && fond.activeElement && fond.activeElement.tagName === "TEXTAREA") return;
    if (!ouvert) {
      const bouton = neuf("button", { className: "ouvrir", onclick: () => ouvrir(true) }, erreurs.length ? `Outils (${erreurs.length} erreur${erreurs.length > 1 ? "s" : ""})` : "Outils");
      if (erreurs.length) bouton.dataset.faute = "";
      return cadre.replaceChildren(bouton);
    }
    const corps = fond.querySelector(".corps"), haut = corps ? corps.scrollTop : 0;
    cadre.replaceChildren(neuf("section", { className: "panneau", ariaLabel: "Outils de RYFLOW" },
      neuf("nav", {}, ...Object.keys(PAGES).map((nom) => neuf("button", { ariaPressed: String(nom === onglet), onclick: () => ((onglet = nom), montrer()) },
        nom[0].toUpperCase() + nom.slice(1) + (nom === "erreurs" && erreurs.length ? ` (${erreurs.length})` : ""))), neuf("button", { onclick: () => ouvrir(false) }, "Fermer")),
      neuf("div", { className: "corps" }, ...PAGES[onglet]())));
    fond.querySelector(".corps").scrollTop = haut;
    viser();
  }
  function ouvrir(oui) {
    ouvert = oui;
    sessionStorage.setItem("ryflow:outils", oui ? onglet : "");
    if (!oui) vise = null;
    montrer();
  }
  addEventListener("scroll", () => viser(), { passive: true });
  addEventListener("keydown", (e) => {
    if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "o") e.preventDefault(), ouvrir(!ouvert);
  });

  addEventListener("DOMContentLoaded", () => {
    document.body.append(hote);
    onglet = sessionStorage.getItem("ryflow:outils") || onglet;
    if (!(onglet in PAGES)) onglet = "journal";
    ouvert = Boolean(sessionStorage.getItem("ryflow:outils"));
    montrer();
    const chercher = () => document.querySelectorAll("facile-island[data-live]").forEach((e) => suivre(e.__island));
    chercher();
    new MutationObserver(chercher).observe(document.querySelector("main"), { childList: true, subtree: true, attributes: true, attributeFilter: ["data-live"] });
  });
}
