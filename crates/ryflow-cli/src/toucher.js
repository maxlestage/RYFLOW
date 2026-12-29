
// Ajouté par RYFLOW : ce que le doigt fait bouger.
// Safari ne montre un bouton enfoncé que si la page écoute le doigt.
document.addEventListener("touchstart", () => {}, { passive: true });

// À la première visite, le moteur met un moment à venir, et l'écran est déjà là :
// ce que l'on touche ou écrit en attendant est retenu, puis rejoué une fois l'application prête.
{
  const ile = document.querySelector("facile-island:not([data-live])");
  const tout = () => [...ile.querySelectorAll("button:not([popovertarget]),button[popovertargetaction]:not(.r-dehors),input,select,textarea,form")];
  if (ile) {
    const avant = tout(), dit = ile.textContent, file = [], fin = new AbortController();
    const noter = (el, geste) => {
      const i = avant.indexOf(el);
      if (i < 0) return;
      // D'un champ, seul compte ce qui y est ; un bouton se touche plusieurs fois.
      const deja = file.findIndex((g) => g.i === i && "valeur" in g);
      if (deja >= 0) file.splice(deja, 1);
      file.push({ i, nom: el.name, ...geste });
    };
    const ecouter = (nom, faire) => addEventListener(nom, faire, { capture: true, signal: fin.signal });
    const champ = ({ target: t }) => noter(t, { valeur: t.value, coche: t.checked });
    ecouter("input", champ);
    ecouter("change", champ);
    ecouter("click", ({ target }) => {
      const bouton = target.closest?.("button");
      if (!bouton) return;
      noter(bouton, {});
      if (avant.includes(bouton)) bouton.setAttribute("aria-busy", "true");
    });
    ecouter("submit", (e) => {
      e.preventDefault();
      noter(e.target, {});
    });
    const rejouer = () => {
      const apres = tout();
      // Ce que l'appareil avait gardé a pu changer l'écran : un bouton n'y a peut-être plus le
      // même sens. Seul un texte écrit retrouve alors son champ, par son nom.
      const pareil = ile.textContent === dit && apres.length === avant.length;
      const texte = (el) => el && !["checkbox", "radio", "range"].includes(el.type);
      for (const [g, el] of file.map((g) => [g, pareil ? apres[g.i] : "valeur" in g && apres.find((e) => e.name === g.nom && texte(e))])) {
        if (!el || !el.isConnected || el.disabled) continue;
        if (!("valeur" in g)) el.matches("form") ? el.requestSubmit() : el.click();
        else if (["checkbox", "radio"].includes(el.type)) el.checked !== g.coche && el.click();
        else if (el.value !== g.valeur) {
          el.value = g.valeur;
          for (const nom of ["input", "change"]) el.dispatchEvent(new Event(nom, { bubbles: true }));
        }
      }
    };
    // Un mouvement commencé avant que l'application vive continue, au lieu de recommencer.
    const mouvements = () => [...ile.querySelectorAll("[data-animate]")].map((e) => e.getAnimations().find((a) => (a.animationName || "").startsWith("r-a-")));
    const debuts = [];
    mouvements().forEach((a, i) => {
      debuts[i] = null;
      if (a) a.ready.then(() => (debuts[i] = a.startTime), () => {});
    });
    new MutationObserver((_, vu) => {
      vu.disconnect();
      const apres = mouvements();
      if (apres.length === debuts.length) apres.forEach((a, i) => a && typeof debuts[i] === "number" && a.timeline === document.timeline && (a.startTime = debuts[i]));
      fin.abort();
      // Après ce que l'appareil avait gardé.
      setTimeout(rejouer);
    }).observe(ile, { attributes: true, attributeFilter: ["data-live"] });
  }
}

// Une fenêtre, un menu ou une bulle sort du bouton que l'on vient de toucher :
// le panneau grandit depuis lui, comme une goutte qui s'étire, et y rentre en se fermant.
{
  const sage = matchMedia("(prefers-reduced-motion: reduce)");
  let bouton = null, place = null, heure = 0, ecran = "", vue = null;
  const SOUPLE = "cubic-bezier(.4,.45,.3,1)";
  // Le panneau, ramené sur le bouton : son centre, et une taille proche de la sienne.
  const chez = (panneau, de) => {
    const a = panneau.getBoundingClientRect();
    const [x, y] = [de.left + de.width / 2 - a.left - a.width / 2, de.top + de.height / 2 - a.top - a.height / 2];
    const part = (n, m) => Math.min(1, Math.max(0.12, n / m)).toFixed(3);
    return { a, translate: `${x.toFixed(1)}px ${y.toFixed(1)}px`, scale: `${part(de.width, a.width)} ${part(de.height, a.height)}` };
  };
  function sortir(panneau, de) {
    // Le style montre déjà le panneau à sa façon : la goutte le remplace.
    for (const a of panneau.getAnimations()) if (a instanceof CSSAnimation) a.cancel();
    const { a, translate, scale } = chez(panneau, de);
    if (!a.width) return;
    const haut = a.top + a.height / 2 < de.top + de.height / 2 ? -1 : 1;
    panneau.animate(
      [
        { translate, scale, opacity: 0 },
        { opacity: 1, offset: 0.3 },
        // Elle s'étire dans le sens où elle va, puis reprend sa forme.
        { translate: `0 ${haut * 6}px`, scale: "0.985 1.02", opacity: 1, offset: 0.62 },
        { translate: "0 0", scale: "1 1", opacity: 1 },
      ],
      { duration: 500, easing: SOUPLE },
    );
  }
  // Le panneau fermé n'est plus là : c'est sa copie, muette et intouchable, qui rentre.
  function rentrer(panneau, a, vers) {
    if (!a.width || sage.matches) return;
    const copie = panneau.cloneNode(true), dehors = document.createElement("div");
    for (const e of [copie, ...copie.querySelectorAll("*")])
      for (const nom of ["name", "autofocus", "autoplay", ...(e.closest("svg") ? [] : ["id"])]) e.removeAttribute(nom);
    dehors.className = "r-sortie";
    dehors.inert = true;
    dehors.setAttribute("aria-hidden", "true");
    const voile = dehors.appendChild(document.createElement("i"));
    if (panneau.matches(".r-dialog")) dehors.append(copie);
    else {
      dehors.className += " " + panneau.closest(".r-menu").className;
      const cadre = dehors.appendChild(document.createElement("div"));
      cadre.setAttribute("popover", "manual");
      cadre.append(copie);
    }
    Object.assign(copie.style, { position: "absolute", left: a.left + "px", top: a.top + "px", width: a.width + "px", height: a.height + "px", maxHeight: "none", margin: 0, overflow: "hidden" });
    document.body.append(dehors);
    copie.scrollTop = a.defile;
    // Sans bouton où rentrer, la copie s'efface sur place.
    const fin = vers && vers.width ? chez(copie, vers) : { translate: "0 12px", scale: "0.96 0.96" };
    const reglage = { duration: 280, easing: "cubic-bezier(.45,.05,.5,.95)", fill: "both" };
    voile.animate([{ opacity: 1 }, { opacity: 0 }], reglage);
    const anime = copie.animate(
      [{ translate: "0 0", scale: "1 1", opacity: 1 }, { opacity: 0.9, offset: 0.55 }, { translate: fin.translate, scale: fin.scale, opacity: 0 }],
      reglage,
    );
    anime.onfinish = anime.oncancel = () => dehors.remove();
  }
  const oublier = () => document.querySelectorAll(".r-sortie").forEach((e) => e.remove());
  const cadrer = (e) => {
    const { left, top, width, height } = e.getBoundingClientRect();
    return { left, top, width, height, defile: e.scrollTop };
  };
  // Où est la fenêtre, noté juste avant le geste qui peut la fermer.
  const noter = () => {
    const fenetre = document.querySelector(".r-voile > .r-dialog");
    if (fenetre) vue = { fenetre, a: cadrer(fenetre) };
  };
  for (const nom of ["click", "keydown", "popstate"]) window.addEventListener(nom, noter, { passive: true, capture: true });
  const retour = () => {
    if (!bouton || ecran !== location.href) return null;
    const b = bouton.isConnected ? bouton : bouton.id && document.getElementById(bouton.id), menu = b && b.closest(".r-menu > [popover]");
    return b && (menu ? menu.previousElementSibling : b).getBoundingClientRect();
  };
  const recent = () => bouton && !sage.matches && performance.now() - heure < 700;
  document.addEventListener("click", (e) => {
    const b = e.target.closest("button, a[href]");
    if (b && !b.matches(".r-dehors") && !b.closest(".r-dialog")) [bouton, place, heure, ecran] = [b, b.getBoundingClientRect(), performance.now(), location.href];
  }, true);
  document.addEventListener("beforetoggle", (e) => {
    const panneau = e.target.matches(".r-menu > [popover]") && e.target.lastElementChild, b = e.target.previousElementSibling;
    if (!panneau || sage.matches) return;
    if (e.newState !== "open") return rentrer(panneau, cadrer(panneau), b.getBoundingClientRect());
    oublier();
    requestAnimationFrame(() => e.target.matches(":popover-open") && sortir(panneau, b.getBoundingClientRect()));
  }, true);
  new MutationObserver((tout) => {
    const ferme = vue && !vue.fenetre.isConnected && vue;
    if (ferme) vue = null;
    if (ferme && !document.querySelector(".r-voile")) return rentrer(ferme.fenetre, ferme.a, retour());
    if (!recent()) return;
    for (const { addedNodes } of tout)
      for (const n of addedNodes) {
        const fenetre = n.nodeType === 1 && (n.matches(".r-voile") ? n : n.querySelector(".r-voile"));
        if (fenetre) return oublier(), sortir(fenetre.querySelector(".r-dialog"), place);
      }
  }).observe(document.body, { childList: true, subtree: true });
}

// La pastille d'un choix ou des onglets coule de l'ancienne place à la nouvelle :
// son bord de devant part le premier, celui de derrière le rattrape.
{
  const choisi = (ou) => ou && ou.querySelector(":scope > label:has(:checked), :scope > a[aria-current]");
  const place = (e) => e && e.getBoundingClientRect();
  const sage = matchMedia("(prefers-reduced-motion: reduce)");
  let choix = null, avant = null, depuis = null;
  function couler(de, vers) {
    const a = place(vers);
    const ecarts = [de.top - a.top, a.right - de.right, a.bottom - de.bottom, de.left - a.left];
    if (sage.matches || !de.width || !a.width || ecarts.every((n) => Math.abs(n) < 1)) return;
    const pose = (part) => ({ inset: ecarts.map((n) => (n * part(n)).toFixed(1) + "px").join(" ") });
    vers.animate([pose(() => 1), { ...pose((n) => (n > 0 ? -0.04 : 0.55)), offset: 0.45 }, pose(() => 0)], {
      duration: 420,
      easing: "cubic-bezier(.3,.7,.3,1)",
      pseudoElement: "::after",
    });
  }
  const retenir = (e) => {
    const ou = e.target.closest && e.target.closest(".r-choice > div");
    if (ou) [choix, avant] = [ou, place(choisi(ou))];
  };
  for (const nom of ["pointerdown", "keydown", "focusin"]) document.addEventListener(nom, retenir, { passive: true, capture: true });
  document.addEventListener("change", (e) => {
    const ou = e.target.closest(".r-choice > div"), de = depuis;
    // Au moment de dessiner : ce choix peut changer toute la page, qui ne se mesure alors qu'une fois.
    if (ou) requestAnimationFrame(() => {
      const vers = choisi(ou);
      if (!vers) return;
      if (de || (ou === choix && avant)) couler(de || avant, vers);
      [choix, avant] = [ou, place(vers)];
    });
  }, true);
  // Un onglet change l'écran, et la barre se redessine avec lui.
  document.addEventListener("click", (e) => {
    const barre = e.target.closest(".r-tabs"), actuel = choisi(barre);
    if (!actuel) return;
    const [de, adresse, finir] = [depuis || place(actuel), actuel.getAttribute("href"), lacher];
    let reste = 40;
    lacher = null;
    requestAnimationFrame(function voir() {
      const vers = choisi(document.querySelector(".r-tabs"));
      const change = vers && vers.getAttribute("href") !== adresse;
      if (!change && --reste) return void requestAnimationFrame(voir);
      if (finir) finir();
      if (change) couler(de, vers);
    });
  }, true);

  // Le doigt posé sur la barre peut glisser : la pastille le suit, et la réponse
  // sous le doigt est choisie quand on le lève.
  let geste = null, lacher = null, mange = 0;
  const BARRES = ".r-choice:not(:disabled) > div, .r-tabs";
  function suivre(heure) {
    const g = geste;
    if (!g || !g.anime) return;
    const boites = g.cases.map(place), centre = (b) => [b.left + b.width / 2, b.top + b.height / 2];
    const loin = (b) => Math.hypot(Math.max(b.left - g.x, 0, g.x - b.right), Math.max(b.top - g.y, 0, g.y - b.bottom));
    const i = boites.reduce((m, b, n) => (loin(b) < loin(boites[m]) ? n : m), 0), b = boites[i];
    if (g.sur !== g.cases[i]) {
      if (g.sur) g.sur.removeAttribute("data-survol");
      (g.sur = g.cases[i]).setAttribute("data-survol", "");
    }
    // Elle reste dans la barre, à la taille de la case la plus proche, un peu plus grande sous le doigt.
    const borne = (n, a, z) => Math.min(Math.max(n, a), Math.max(a, z));
    const rangee = boites.filter((k) => Math.abs(k.top - b.top) < 4), colonne = boites.filter((k) => Math.abs(k.left - b.left) < 4);
    const x = borne(g.x, Math.min(...rangee.map((k) => k.left)) + b.width / 2, Math.max(...rangee.map((k) => k.right)) - b.width / 2);
    const y = g.debout ? borne(g.y, Math.min(...colonne.map((k) => k.top)) + b.height / 2, Math.max(...colonne.map((k) => k.bottom)) - b.height / 2) : centre(b)[1];
    const but = [x, y, b.width + 4, b.height + 4], part = 1 - Math.exp(-Math.min(64, heure - g.heure || 16) / 45);
    g.heure = heure;
    g.boite = g.boite.map((n, k) => n + (but[k] - n) * part);
    const [cx, cy, l, h] = g.boite, a = place(g.actif);
    const pose = { inset: [cy - h / 2 - a.top, a.right - cx - l / 2, a.bottom - cy - h / 2, cx - l / 2 - a.left].map((n) => n.toFixed(1) + "px").join(" ") };
    g.anime.effect.setKeyframes([pose, pose]);
    requestAnimationFrame(suivre);
  }
  function commencer() {
    const g = geste, a = place(g.actif);
    g.boite = [a.left + a.width / 2, a.top + a.height / 2, a.width, a.height];
    g.anime = g.actif.animate([{ inset: "0px" }, { inset: "0px" }], { duration: 1, fill: "both", pseudoElement: "::after" });
    g.anime.pause();
    g.ou.setAttribute("data-glisse", "");
    requestAnimationFrame(suivre);
  }
  function terminer(choisir) {
    const g = geste;
    geste = null;
    if (!g || !g.anime) return;
    const [cx, cy, l, h] = g.boite, sur = g.sur || g.actif;
    const de = new DOMRect(cx - l / 2, cy - h / 2, l, h);
    const finir = () => {
      g.anime.cancel();
      g.ou.removeAttribute("data-glisse");
      if (g.sur) g.sur.removeAttribute("data-survol");
    };
    mange = performance.now();
    if (!choisir || sur === g.actif) return finir(), couler(de, g.actif);
    depuis = de;
    // La barre d'onglets attend le nouvel écran pour rendre la pastille.
    if (g.ou.matches(".r-tabs")) lacher = finir;
    else finir();
    // La case elle-même, et non son étiquette : rien ne prend le cadre du clavier.
    (sur.control || sur).click();
    depuis = null;
  }
  document.addEventListener("pointerdown", (e) => {
    const ou = e.isPrimary && !e.button && !sage.matches && e.target.closest(BARRES), actif = choisi(ou);
    geste = null;
    if (!actif) return;
    const cases = [...ou.children].filter((c) => c.matches("label, a"));
    const [u, z] = [place(cases[0]), place(cases[cases.length - 1])];
    geste = { ou, actif, cases, x0: e.clientX, y0: e.clientY, x: e.clientX, y: e.clientY, debout: z.top - u.top > 4, id: e.pointerId };
  }, { passive: true, capture: true });
  document.addEventListener("pointermove", (e) => {
    if (!geste || e.pointerId !== geste.id) return;
    [geste.x, geste.y] = [e.clientX, e.clientY];
    if (!geste.anime && Math.hypot(geste.debout ? geste.y - geste.y0 : 0, geste.x - geste.x0) > 8) commencer();
  }, { passive: true, capture: true });
  document.addEventListener("pointerup", () => terminer(true), true);
  document.addEventListener("pointercancel", () => terminer(false), true);
  // Un interrupteur se tire aussi : son bouton suit le doigt, et penche du côté le plus proche.
  let tire = null;
  const rem = () => parseFloat(getComputedStyle(document.documentElement).fontSize);
  const bouton = (part, large) => ({ marginLeft: (part * (2.8 - large) * rem()).toFixed(1) + "px", width: (large * rem()).toFixed(1) + "px" });
  document.addEventListener("pointerdown", (e) => {
    const bon = e.isPrimary && !e.button && !sage.matches && e.target.matches && e.target.matches(".r-toggle input:enabled");
    tire = bon ? { sur: e.target, id: e.pointerId, x0: e.clientX, y0: e.clientY, de: Number(e.target.checked) } : null;
  }, { passive: true, capture: true });
  document.addEventListener("pointermove", (e) => {
    const t = tire;
    if (!t || e.pointerId !== t.id || (!t.anime && Math.abs(e.clientX - t.x0) < 6)) return;
    t.part = Math.min(1, Math.max(0, t.de + (e.clientX - t.x0) / rem()));
    const pose = bouton(t.part, 1.8);
    if (!t.anime) {
      t.anime = t.sur.animate([pose, pose], { duration: 1, fill: "both", pseudoElement: "::before" });
      t.anime.pause();
    } else t.anime.effect.setKeyframes([pose, pose]);
    t.sur.dataset.pris = Number(t.part > 0.5);
  }, { passive: true, capture: true });
  // Le bouton d'un réglage grossit tant qu'on le tient.
  let tenu = null;
  document.addEventListener("pointerdown", (e) => {
    if (e.isPrimary && e.target.matches && e.target.matches("input[type=range]:enabled")) (tenu = e.target).dataset.pris = "";
  }, { passive: true, capture: true });
  for (const nom of ["pointerup", "pointercancel"]) document.addEventListener(nom, () => {
    if (tenu) delete tenu.dataset.pris;
    tenu = null;
  }, true);
  const poser = (choisir) => {
    const t = tire;
    tire = null;
    if (!t || !t.anime) return;
    const fin = choisir ? Number(t.part > 0.5) : t.de;
    mange = performance.now();
    t.anime.cancel();
    t.sur.animate([bouton(t.part, 1.8), bouton(fin, 1.5)], { duration: 260, easing: "cubic-bezier(.3,1.5,.5,1)", pseudoElement: "::before" });
    if (fin !== t.de) t.sur.click();
    delete t.sur.dataset.pris;
  };
  document.addEventListener("pointerup", () => poser(true), true);
  document.addEventListener("pointercancel", () => poser(false), true);
  document.addEventListener("dragstart", (e) => e.target.closest && e.target.closest(".r-tabs") && e.preventDefault(), true);
  // Après un glissement, le clic que le navigateur ajoute ne compte pas.
  window.addEventListener("click", (e) => {
    if (!e.isTrusted || performance.now() - mange > 80 || !e.target.closest(BARRES + ", .r-toggle")) return;
    e.preventDefault();
    e.stopImmediatePropagation();
  }, true);
}

// Un écran arrive dans un sens : il grandit depuis ce que l'on a touché, recule
// quand on revient, et glisse du côté de l'onglet choisi. Il ne sort jamais des marges.
{
  let pile = [location.href], touche = null, cote = 0, montre = false, dernier = null;
  const regler = (neuf, place, taille, clair = 0) => {
    neuf.style.setProperty("--de-place", place);
    neuf.style.setProperty("--de-taille", taille);
    neuf.style.setProperty("--de-clair", clair);
  };
  document.addEventListener("click", (e) => {
    const b = e.target.closest("button, a[href]"), onglets = b && b.closest(".r-tabs");
    [touche, cote, montre] = [null, 0, false];
    if (!b) return;
    const r = b.getBoundingClientRect(), actuel = onglets && onglets.querySelector("[aria-current]");
    if (r.width) touche = { x: r.left + r.width / 2, y: r.top + r.height / 2, heure: performance.now() };
    if (actuel) cote = Math.sign([...onglets.children].indexOf(b) - [...onglets.children].indexOf(actuel));
  }, true);
  // Safari a déjà fait glisser la page sous le doigt : il n'y a rien à ajouter,
  // que l'écran soit dessiné avant que cet écouteur l'apprenne, ou après.
  window.addEventListener("popstate", (e) => {
    montre = !!e.hasUAVisualTransition;
    if (montre && dernier && performance.now() - dernier.heure < 100) {
      regler(dernier.neuf, "0 0", 1, 1);
      montre = false;
    }
  }, true);
  new MutationObserver((tout) => {
    const neuf = tout.flatMap((m) => [...m.addedNodes]).find((n) => n.nodeType === 1 && n.matches("[data-neuf]"));
    if (!neuf) return;
    // Ce qui est plus bas que l'écran n'arrive pas : personne ne le voit, et chaque bloc qui bouge coûte.
    const bas = [...neuf.children].map((e) => e.getBoundingClientRect().top > innerHeight);
    [...neuf.children].forEach((e, i) => bas[i] && e.setAttribute("data-loin", ""));
    const ici = location.href, revient = pile[pile.length - 2] === ici;
    if (revient) pile.pop();
    else if (pile[pile.length - 1] !== ici) pile = [...pile.slice(-49), ici];
    const t = touche && performance.now() - touche.heure < 1500 ? touche : null;
    dernier = { neuf, heure: performance.now() };
    if (montre) regler(neuf, "0 0", 1, 1);
    else if (cote && t) regler(neuf, cote * 1.1 + "rem 0", 1);
    else if (revient) regler(neuf, "0 0", 1.03);
    else if (t) regler(neuf, "0 0", 0.92);
    [touche, cote, montre] = [null, 0, false];
    // Tous les blocs grandissent autour du même point, comme une seule page. Le point
    // passe par leur place de départ : posé sur eux, il ferait sauter un bouton que l'on presse.
    const taille = parseFloat(neuf.style.getPropertyValue("--de-taille") || 1);
    if (taille === 1) return;
    const x = revient ? innerWidth / 2 : t.x, y = revient ? innerHeight / 2 : t.y;
    const places = [...neuf.children].map((e) => [e, e.offsetLeft + e.offsetWidth / 2, e.offsetTop + e.offsetHeight / 2]);
    const { left, top } = neuf.getBoundingClientRect();
    for (const [e, cx, cy] of places) {
      const ecarts = [x - left - cx + neuf.offsetLeft, y - top - cy + neuf.offsetTop];
      e.style.setProperty("--de-place", ecarts.map((n) => ((1 - taille) * n).toFixed(1) + "px").join(" "));
    }
  }).observe(document.body, { childList: true, subtree: true });
}

// La fin d'une liste demande la suite dès qu'elle approche, une fois par suite reçue ;
// un message qui passe s'en va seul, sauf tant qu'on le tient ou qu'on le lit au clavier.
{
  const vue = document.querySelector("main"), prete = new WeakMap();
  const longueur = (e) => e.parentElement ? e.parentElement.querySelectorAll("li").length + e.parentElement.children.length : 0;
  const voir = new IntersectionObserver((tout) => tout.forEach(({ target: e, isIntersecting }) => isIntersecting && demander(e)), { rootMargin: "0px 0px 400px" });
  const demander = (e) => {
    if (!document.querySelector("[data-live]") || e.hasAttribute("aria-busy") || prete.get(e) === longueur(e)) return;
    prete.set(e, longueur(e));
    e.click();
  };
  let message = null, texte = "", minuterie = 0;
  const partir = () => {
    minuterie = setTimeout(() => (message && message.isConnected && (message.matches(":hover,:focus-visible") ? partir() : message.click())), 4000);
  };
  const regarder = () => {
    for (const e of document.querySelectorAll(".r-more")) {
      voir.unobserve(e);
      voir.observe(e);
    }
    const la = document.querySelector(".r-toast>button");
    if (la === message && (!la || la.textContent === texte)) return;
    clearTimeout(minuterie);
    [message, texte] = [la, la ? la.textContent : ""];
    if (la) partir();
  };
  let attend = false;
  new MutationObserver(() => {
    if (attend) return;
    attend = true;
    requestAnimationFrame(() => ((attend = false), regarder()));
  }).observe(vue, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ["aria-busy", "data-live"] });
  regarder();
}

// Les gestes d'un téléphone. Le navigateur fait glisser les lignes lui-même ; ici, on les
// referme, on tire l'écran pour l'actualiser, et une fenêtre vers le bas pour la fermer.
{
  const refermer = (sauf, doux) => {
    for (const l of document.querySelectorAll(".r-swipe")) if (l !== sauf && l.scrollLeft) l.scrollTo({ left: 0, behavior: doux ? "smooth" : "instant" });
  };
  addEventListener("pointerdown", (e) => refermer(e.target.closest && e.target.closest(".r-swipe"), true), { passive: true, capture: true });
  // Le bouton touché : la ligne suivante peut prendre la place de celle-ci, et doit être fermée.
  // Et une seconde fois : une ligne redessinée revient d'elle-même là où elle s'était arrêtée.
  addEventListener("click", (e) => e.target.closest(".r-swipe>:last-child button") && [0, 60, 160].forEach((ms) => setTimeout(refermer, ms)), true);

  // Un geste vers le bas, commencé tout en haut. `suivre` reçoit la distance, `lever` la distance et l'élan.
  let geste = null;
  const bouger = (e) => {
    const t = e.touches[0], g = geste;
    if (!g) return;
    const dx = t.clientX - g.x, dy = t.clientY - g.y;
    if (!g.pris) {
      if (Math.hypot(dx, dy) < 6) return;
      if (dy <= Math.abs(dx) || !e.cancelable) return finir();
      g.pris = true;
    }
    e.preventDefault();
    const heure = e.timeStamp;
    g.elan = 0.6 * g.elan + (0.4 * (dy - g.dy)) / Math.max(heure - g.heure, 1);
    [g.dy, g.heure] = [dy, heure];
    g.suivre(Math.max(0, dy));
  };
  const finir = () => {
    geste = null;
    document.removeEventListener("touchmove", bouger);
  };
  const lever = () => {
    const g = geste;
    finir();
    if (g && g.pris) g.lever(Math.max(0, g.dy), g.elan);
  };
  document.addEventListener("touchend", lever, { passive: true });
  document.addEventListener("touchcancel", () => {
    if (geste) geste.dy = geste.elan = 0;
    lever();
  }, { passive: true });

  const actualiser = (r) => ({
    suivre(dy) {
      const h = 96 * (1 - Math.exp(-dy / 150)), pret = h >= 56;
      r.dataset.tire = "";
      r.style.height = h + "px";
      r.style.setProperty("--tire", Math.min(1, h / 56));
      if (pret && !this.pret && typeof ryflowHote === "function") ryflowHote("haptic", { style: "light" }).catch(() => {});
      this.pret = pret;
    },
    lever() {
      delete r.dataset.tire;
      r.style.height = r.style.scale = "";
      r.style.removeProperty("--tire");
      if (this.pret) r.click();
    },
  });
  const baisser = (panneau, fermer) => ({
    suivre: (dy) => ((panneau.style.animation = "none"), (panneau.style.translate = `0 ${dy}px`)),
    lever(dy, elan) {
      if (dy > Math.min(120, panneau.offsetHeight / 3) || elan > 0.6) fermer();
      // Fermée, elle n'est plus là ; sinon, elle reprend sa place.
      setTimeout(() => {
        if (!panneau.isConnected || !panneau.style.translate) return;
        const de = panneau.style.translate;
        panneau.style.translate = "";
        if (panneau.offsetHeight) panneau.animate([{ translate: de }, { translate: "0 0" }], { duration: 300, easing: "cubic-bezier(.2,.8,.3,1)" });
      }, 60);
    },
  });
  document.addEventListener("touchstart", (e) => {
    if (e.touches.length > 1 || !e.target.closest) return finir();
    const seul = e.target.closest("input[type=range],textarea,select,.r-choice>div,.r-toggle input");
    const fenetre = e.target.closest(".r-voile[data-ferme] .r-dialog"), bulle = e.target.closest(".r-menu>[popover]>div"), r = document.querySelector(".r-refresh:not([aria-busy])");
    let quoi = null;
    if (seul) return;
    if (fenetre) quoi = fenetre.scrollTop <= 0 && baisser(fenetre, () => fenetre.previousElementSibling.click());
    else if (bulle) quoi = bulle.scrollTop <= 0 && matchMedia("(max-width:40rem)").matches && baisser(bulle, () => bulle.parentElement.hidePopover());
    else if (r && scrollY <= 0 && !document.querySelector(".r-voile")) quoi = actualiser(r);
    if (!quoi) return;
    geste = Object.assign(quoi, { x: e.touches[0].clientX, y: e.touches[0].clientY, dy: 0, elan: 0, heure: e.timeStamp });
    // Écouté pendant ce geste seulement : le défilement, lui, n'attend personne.
    document.addEventListener("touchmove", bouger, { passive: false });
  }, { passive: true });
}

// Un appareil qui ne suit pas perd les effets un par un : la finesse de la courbure,
// puis la courbure, puis la transparence. Rien ne se mesure au repos,
// et si alléger ne sert à rien, le verre n'y était pour rien : il revient.
{
  const LENT = 40, FENETRE = 20;
  const calme = matchMedia("(prefers-reduced-transparency: reduce), (prefers-contrast: more), (forced-colors: active)");
  let ecarts = [], avant = 0, jusque = 0, attente = performance.now() + 2500, tourne = false, lentes = 0, palier = 0, premier = 0, fini = false;
  const passer = (n) => {
    palier = n;
    if (n) document.documentElement.dataset.allege = n;
    else delete document.documentElement.dataset.allege;
  };
  function juger(heure) {
    const milieu = ecarts.sort((a, b) => a - b)[FENETRE / 2];
    ecarts = [];
    if (palier === 3) {
      fini = true;
      if (milieu > premier * 0.85) passer(0);
      return;
    }
    lentes = milieu > LENT ? lentes + 1 : 0;
    // Une lenteur passagère ne compte pas : il en faut deux de suite pour commencer.
    if (lentes < (palier ? 1 : 2)) return;
    if (!palier) premier = milieu;
    lentes = 0;
    attente = heure + 400;
    passer(palier + 1);
  }
  function mesurer(heure) {
    const ecart = heure - avant;
    if (avant && avant > attente && ecart < 250) ecarts.push(ecart);
    avant = heure;
    if (ecarts.length === FENETRE) juger(heure);
    if (heure < jusque && !fini) requestAnimationFrame(mesurer);
    else tourne = false;
  }
  const bouger = (e) => {
    if (fini || calme.matches || (e.type === "pointermove" && !e.buttons)) return;
    jusque = performance.now() + 400;
    if (tourne) return;
    [tourne, avant] = [true, 0];
    requestAnimationFrame(mesurer);
  };
  for (const nom of ["scroll", "pointerdown", "pointermove", "click"]) addEventListener(nom, bouger, { passive: true, capture: true });
}
