
// Ajouté par RYFLOW : ce que le doigt fait bouger.
// Safari ne montre un bouton enfoncé que si la page écoute le doigt.
document.addEventListener("touchstart", () => {}, { passive: true });

// Une fenêtre, un menu ou une bulle sort du bouton que l'on vient de toucher :
// le panneau grandit depuis lui, comme une goutte qui s'étire.
{
  const sage = matchMedia("(prefers-reduced-motion: reduce)");
  let bouton = null, place = null, heure = 0;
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
  const recent = () => bouton && !sage.matches && performance.now() - heure < 700;
  document.addEventListener("click", (e) => {
    const b = e.target.closest("button, a[href]");
    if (b && !b.matches(".r-dehors") && !b.closest(".r-dialog")) [bouton, place, heure] = [b, b.getBoundingClientRect(), performance.now()];
  }, true);
  document.addEventListener("beforetoggle", (e) => {
    const panneau = e.target.matches(".r-menu > [popover]") && e.target.lastElementChild, b = e.target.previousElementSibling;
    if (!panneau || sage.matches) return;
    if (e.newState === "open") requestAnimationFrame(() => e.target.matches(":popover-open") && sortir(panneau, b.getBoundingClientRect()));
  }, true);
  new MutationObserver((tout) => {
    if (!recent()) return;
    for (const { addedNodes } of tout)
      for (const n of addedNodes) {
        const fenetre = n.nodeType === 1 && (n.matches(".r-voile") ? n : n.querySelector(".r-voile"));
        if (fenetre) return sortir(fenetre.querySelector(".r-dialog"), place);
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
    const ou = e.target.closest(".r-choice > div"), vers = choisi(ou);
    if (!vers) return;
    if (depuis || (ou === choix && avant)) couler(depuis || avant, vers);
    [choix, avant] = [ou, place(vers)];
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
  document.addEventListener("dragstart", (e) => e.target.closest && e.target.closest(".r-tabs") && e.preventDefault(), true);
  // Après un glissement, le clic que le navigateur ajoute ne compte pas.
  window.addEventListener("click", (e) => {
    if (!e.isTrusted || performance.now() - mange > 80 || !e.target.closest(BARRES)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
  }, true);
}
