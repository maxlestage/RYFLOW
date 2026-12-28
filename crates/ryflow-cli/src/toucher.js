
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
  let choix = null, avant = null;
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
    if (ou === choix && avant) couler(avant, vers);
    [choix, avant] = [ou, place(vers)];
  }, true);
  // Un onglet change l'écran, et la barre se redessine avec lui.
  document.addEventListener("click", (e) => {
    const barre = e.target.closest(".r-tabs"), actuel = choisi(barre);
    if (!actuel) return;
    const [de, adresse] = [place(actuel), actuel.getAttribute("href")];
    let reste = 40;
    requestAnimationFrame(function voir() {
      const vers = choisi(document.querySelector(".r-tabs"));
      if (vers && vers.getAttribute("href") !== adresse) couler(de, vers);
      else if (--reste) requestAnimationFrame(voir);
    });
  }, true);
}
