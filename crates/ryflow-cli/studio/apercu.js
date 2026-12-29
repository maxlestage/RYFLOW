// Ouvert seul, à `#/app/THEME/PAQUET`, l'aperçu est une application : il l'habille, et explique
// comment la poser sur l'écran d'accueil. Toute l'application est dans l'adresse.
if (window.parent === window && location.hash.startsWith("#/app/")) {
  const [, , theme, paquet] = location.hash.split("/"), lire = (x) => new TextDecoder().decode(Uint8Array.from(atob(x.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0)));
  const MOTS = {
    fr: ["Touchez Partager", "puis « Sur l'écran d'accueil ».", "Installer", "Plus tard", "Dans le menu du navigateur, touchez « Installer l'application »."],
    en: ["Tap Share", "then “Add to Home Screen”.", "Install", "Later", "In the browser menu, tap “Install app”."],
    es: ["Toque Compartir", "y luego «Añadir a pantalla de inicio».", "Instalar", "Más tarde", "En el menú del navegador, toque «Instalar aplicación»."],
  }[document.documentElement.lang] || [];
  let nom = "Application";
  try {
    nom = JSON.parse(lire(paquet))[0] || nom;
  } catch {}
  // Une icône à son initiale, pour la reconnaître sur l'écran d'accueil ; sans lettre, celle de RYFLOW.
  const lettre = (nom.normalize("NFD").match(/[a-z0-9]/i) || [""])[0].toLowerCase();
  const tete = document.head, icone = lettre ? new URL(`icones/${lettre}.png`, document.currentScript.src).href : new URL("assets/icone.png", location.href).href, base = location.href.split("#")[0];
  const poser = (balise, quoi) => tete.append(Object.assign(document.createElement(balise), quoi));
  document.title = nom;
  // iOS garde l'adresse de la page quand elle n'a pas de manifeste ; Android en veut un, à son nom.
  for (const e of tete.querySelectorAll("link[rel=manifest],link[rel=apple-touch-icon],link[rel=icon],meta[name^=apple-mobile]")) e.remove();
  for (const [name, content] of [["apple-mobile-web-app-capable", "yes"], ["mobile-web-app-capable", "yes"], ["apple-mobile-web-app-title", nom], ["apple-mobile-web-app-status-bar-style", "default"]]) poser("meta", { name, content });
  poser("link", { rel: "apple-touch-icon", href: icone });
  poser("link", { rel: "icon", href: icone });
  const ios = /iPhone|iPad|iPod/.test(navigator.userAgent) || (navigator.maxTouchPoints > 1 && /Mac/.test(navigator.platform));
  if (!ios) poser("link", { rel: "manifest", href: "data:application/manifest+json," + encodeURIComponent(JSON.stringify({ id: base + "?" + encodeURIComponent(nom), name: nom, short_name: nom.slice(0, 12), start_url: base + `#/app/${theme}/${paquet}`, scope: base, display: "standalone", icons: [{ src: icone, sizes: "512x512", type: "image/png", purpose: "any" }] })) });
  // Son thème, calculé par l'éditeur du Studio, puis gardé pour s'ouvrir sans réseau.
  const habiller = (css) => css && (document.querySelector("style").textContent = css);
  if (theme && theme !== "0") {
    const cle = "ryflow:theme:" + theme;
    const garde = localStorage.getItem(cle);
    if (garde) habiller(garde);
    else {
      const studio = document.currentScript.src;
      fetch(new URL("editeur.wasm", studio)).then((r) => r.arrayBuffer()).then((o) => WebAssembly.instantiate(o)).then(({ instance: { exports: e } }) => {
        for (const o of new TextEncoder().encode(JSON.stringify({ quoi: "projet", projet: lire(theme) }))) e.entree(o);
        const { ok } = JSON.parse(new TextDecoder().decode(Uint8Array.from({ length: e.demander() }, (_, i) => e.sortie(i))));
        if (ok) habiller(ok.css), localStorage.setItem(cle, ok.css);
      }).catch(() => {});
    }
  }
  // La façon de l'installer, une fois, et jamais dans l'application installée.
  const installee = navigator.standalone || matchMedia("(display-mode: standalone)").matches;
  let proposer = null;
  addEventListener("beforeinstallprompt", (e) => (e.preventDefault(), (proposer = e), dire()));
  function dire() {
    let b = document.getElementById("ryflow_installer");
    if (!b) {
      b = document.createElement("aside");
      b.id = "ryflow_installer";
      b.style.cssText = "position:fixed;z-index:99;inset:auto .75rem calc(.75rem + env(safe-area-inset-bottom));display:grid;gap:.6rem;max-width:26rem;margin-inline:auto;padding:1rem 1.1rem;border-radius:1.4rem;background:#04222a;color:#fff;font:1rem/1.4 system-ui,sans-serif;box-shadow:0 1rem 3rem rgb(0 12 16/.4)";
      document.body.append(b);
    }
    const bouton = (texte, fort, faire) => {
      const x = Object.assign(document.createElement("button"), { type: "button", textContent: texte, onclick: faire });
      x.style.cssText = `min-height:44px;padding:.5rem 1.1rem;border:0;border-radius:2rem;font:600 1rem system-ui,sans-serif;box-shadow:none;${fort ? "background:#fff;color:#04222a" : "background:#ffffff1f;color:#fff"}`;
      return x;
    };
    const texte = document.createElement("p"), rangee = document.createElement("div");
    rangee.style.cssText = "display:flex;gap:.6rem;flex-wrap:wrap";
    const dessin = Object.assign(document.createElement("img"), { src: icone, alt: "", width: 48, height: 48 });
    dessin.style.cssText = "width:48px;height:48px;border-radius:11px;flex:none";
    texte.style.cssText = "margin:0;display:flex;gap:.8rem;align-items:center";
    const mots = document.createElement("span");
    mots.textContent = proposer ? `${nom}` : ios ? `${MOTS[0]}, ${MOTS[1]}` : MOTS[4];
    if (proposer) rangee.append(bouton(MOTS[2], true, async () => (await proposer.prompt(), b.remove())));
    rangee.append(bouton(MOTS[3], false, () => b.remove()));
    texte.append(dessin, mots);
    b.replaceChildren(texte, rangee);
  }
  if (!installee) addEventListener("DOMContentLoaded", dire);
  // Elle garde ses données même quand l'appareil manque de place.
  else navigator.storage?.persist?.();
} else {
  const studio = window.parent, dire = (quoi) => studio.postMessage({ ryflow: true, ...quoi }, "*");
  let essai = false, vise = "", glisse = null, tot = null;
  const cadre = document.createElement("div"), trait = document.createElement("div");
  const bas = "position:fixed;z-index:2147483600;pointer-events:none;display:none;";
  cadre.style.cssText = bas + "border:2px solid #1a56d6;border-radius:6px;box-shadow:0 0 0 1px #fff";
  trait.style.cssText = bas + "background:#1a56d6;border-radius:3px;box-shadow:0 0 0 1px #fff";
  addEventListener("DOMContentLoaded", () => {
    document.body.append(cadre, trait);
    // Le Studio a déjà ses outils.
    document.head.append(Object.assign(document.createElement("style"), { textContent: "ryflow-outils,#ryflow_faute{display:none!important}[data-edite] *{-webkit-touch-callout:none;-webkit-user-select:none!important;user-select:none!important}" }));
    // Sur le site, l'aperçu exécute lui-même le programme, et dit ce qui ne va pas.
    let faute = "";
    new MutationObserver(() => {
      const e = document.getElementById("ryflow_faute"), dite = e ? e.textContent : "";
      if (dite !== faute) dire({ faute: (faute = dite) });
    }).observe(document.querySelector("main"), { childList: true, subtree: true, characterData: true });
    dire({ pret: true });
    // Les composants ne disent d'où ils viennent qu'une fois l'application vivante :
    // le dernier toucher d'avant est retenu.
    const ile = document.querySelector("facile-island:not([data-live])");
    if (ile) new MutationObserver((_, vu) => (vu.disconnect(), requestAnimationFrame(() => {
      const e = tot && !essai && !vise && marque(document.elementFromPoint(tot.x, tot.y));
      tot = null;
      if (e) (vise = e.dataset.source), montrer(), dire({ choisi: vise });
    }))).observe(ile, { attributes: true, attributeFilter: ["data-live"] });
  });

  // Un interrupteur ou un réglage porte sa marque sur son champ ; on montre toute son étiquette.
  const TOUT = "label,fieldset,.r-field,.r-menu,.r-audio,.r-dialog";
  const boite = (e) => {
    const tout = e.parentElement && e.parentElement.closest(TOUT);
    return tout && tout.querySelector("[data-source]") === e && !tout.matches("[data-source]") ? tout : e;
  };
  const marque = (e) => {
    if (!e || !e.closest) return null;
    const la = e.closest("[data-source]"), tout = e.closest(TOUT), dedans = tout && !tout.matches("[data-source]") && tout.querySelector("[data-source]");
    return dedans && boite(dedans) === tout && (!la || la.contains(tout)) ? dedans : la;
  };
  const element = (source) => [...document.querySelectorAll("[data-source]")].find((e) => e.dataset.source === source);
  const montrer = (aller) => {
    const e = !essai && vise && element(vise);
    cadre.style.display = e ? "" : "none";
    if (!e) return;
    if (aller) boite(e).scrollIntoView({ block: "nearest", behavior: "smooth" });
    const b = boite(e).getBoundingClientRect();
    Object.assign(cadre.style, { left: b.left - 3 + "px", top: b.top - 3 + "px", width: b.width + 6 + "px", height: b.height + 6 + "px" });
  };
  setInterval(montrer, 120);

  // Où irait ce que l'on tient ici : devant, derrière ou dans un composant.
  const lieu = (x, y, sauf) => {
    let e = marque(document.elementsFromPoint(x, y).find((n) => marque(n)));
    while (e && sauf && e.closest(`[data-source="${CSS.escape(sauf)}"]`)) e = marque(boite(e).parentElement);
    if (!e) return null;
    const dedans = ["r-column", "r-row", "r-stack", "r-grid", "r-glass", "r-list"].some((c) => e.classList.contains(c));
    const b = boite(e).getBoundingClientRect(), couche = getComputedStyle(boite(e).parentElement);
    const large = couche.display === "flex" && couche.flexDirection === "row";
    const part = large ? (x - b.left) / b.width : (y - b.top) / b.height;
    // Au bord d'un conteneur, à côté de lui ; au milieu, dans lui.
    const side = dedans && part > 0.12 && part < 0.88 ? "inside" : part < 0.5 ? "before" : "after";
    return { source: e.dataset.source, side, b, large };
  };
  const tracer = (l) => {
    trait.style.display = l ? "" : "none";
    if (!l) return;
    const { b, side, large } = l;
    const [x, y, w, h] = side === "inside" ? [b.left + 8, b.bottom - 8, b.width - 16, 4]
      : large ? [(side === "before" ? b.left : b.right) - 2, b.top, 4, b.height]
      : [b.left, (side === "before" ? b.top - 6 : b.bottom + 2), b.width, 4];
    Object.assign(trait.style, { left: x + "px", top: y + "px", width: w + "px", height: h + "px" });
  };

  // Modifier : un toucher choisit, un glissement déplace. Rien n'arrive à l'application.
  for (const nom of ["click", "submit", "change", "input", "keydown"]) addEventListener(nom, (e) => {
    if (essai) return;
    e.stopImmediatePropagation();
    if (nom === "keydown") return dire({ touche: e.key, ctrl: e.ctrlKey || e.metaKey, maj: e.shiftKey });
    e.preventDefault();
  }, true);
  addEventListener("pointerdown", (e) => {
    if (essai || !e.isPrimary) return;
    e.stopImmediatePropagation();
    const m = marque(e.target);
    if (!m) tot = { x: e.clientX, y: e.clientY };
    glisse = m && { source: m.dataset.source, x: e.clientX, y: e.clientY, id: e.pointerId, lieu: null, tient: e.pointerType === "mouse" };
    // Au doigt, il faut appuyer un instant : sinon, on fait défiler.
    if (glisse && !glisse.tient) glisse.attente = setTimeout(() => glisse && ((glisse.tient = true), (cadre.style.background = "#1a56d633")), 350);
  }, true);
  addEventListener("contextmenu", (e) => !essai && e.preventDefault(), true);
  addEventListener("touchmove", (e) => !essai && glisse && glisse.tient && e.preventDefault(), { passive: false, capture: true });
  addEventListener("pointermove", (e) => {
    const g = glisse;
    if (essai || !g || e.pointerId !== g.id) return;
    const loin = Math.hypot(e.clientX - g.x, e.clientY - g.y) > 8;
    if (!g.tient) return loin && (clearTimeout(g.attente), (glisse = null));
    if (loin || g.lieu) tracer((g.lieu = lieu(e.clientX, e.clientY, g.source)));
    if (loin) e.preventDefault();
  }, { capture: true, passive: false });
  const lacher = (e) => {
    const g = glisse;
    if (!essai) e.stopImmediatePropagation();
    glisse = null;
    tracer(null);
    cadre.style.background = "";
    if (essai || !g || e.pointerId !== g.id) return;
    clearTimeout(g.attente);
    if (e.type === "pointerup" && g.lieu) return dire({ deplace: g.source, vers: g.lieu.source, side: g.lieu.side });
    if (e.type === "pointerup") (vise = g.source), montrer(), dire({ choisi: g.source });
  };
  window.addEventListener("pointerup", lacher, true);
  window.addEventListener("pointercancel", lacher, true);

  addEventListener("message", (e) => {
    if (e.source !== studio) return;
    const m = e.data || {};
    if ("vise" in m) (vise = m.vise), montrer(true);
    if ("essai" in m) (essai = m.essai), document.documentElement.toggleAttribute("data-edite", !essai), montrer();
    if ("theme" in m) m.theme ? document.documentElement.setAttribute("data-theme", m.theme) : document.documentElement.removeAttribute("data-theme");
    if (m.survol) {
      const l = lieu(...m.survol);
      tracer(l);
      dire({ lieu: l && { source: l.source, side: l.side } });
    }
    if (m.fini) tracer(null);
    // Le même écran, dans la nouvelle version.
    if (m.programme) location.replace("#/essai/" + m.programme + (/^#\/essai\/[^/]*(\/.*)$/.exec(location.hash) || ["", ""])[1]);
    if (m.css) document.querySelector("style").textContent = m.css;
    if (m.rejouer) for (const a of document.getAnimations()) if ((a.animationName || "").startsWith("r-a-")) a.currentTime = 0;
  });
  addEventListener("error", (e) => dire({ erreur: e.message }));
}
