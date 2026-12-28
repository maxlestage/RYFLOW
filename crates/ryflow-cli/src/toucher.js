
// Ajouté par RYFLOW : ce que le doigt fait bouger.
// Safari ne montre un bouton enfoncé que si la page écoute le doigt.
document.addEventListener("touchstart", () => {}, { passive: true });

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
