// Ajouté par `ryflow dev` : l'application refaite prend la place de l'ancienne sans recharger
// la page. Le moteur est déjà là, et l'état passe de l'une à l'autre.
const ETAT = "facile:ryflow:dev", SUITE = "ryflow:suite";
// Une page rechargée à la main repart de `init` ; rechargée par `ryflow dev`, elle garde l'état.
if (!sessionStorage.getItem(SUITE)) sessionStorage.removeItem(ETAT);
sessionStorage.removeItem(SUITE);
let avant = null, fois = 0, occupe = false;

const recharger = () => {
  sessionStorage.setItem(SUITE, "1");
  location.reload();
};
const moteur = (page) => [...page.querySelectorAll("script[src^=_ryflow]")].map((s) => s.getAttribute("src")).join(" ");

async function changer() {
  const reponse = await fetch("/", { cache: "no-store" });
  const page = new DOMParser().parseFromString(await reponse.text(), "text/html");
  const [ici, venue] = [document, page].map((d) => d.querySelector("facile-island"));
  // Sans îlot, avec un autre moteur, ou après beaucoup d'essais, la page se recharge.
  if (!ici || !venue || !("live" in ici.dataset) || moteur(page) !== moteur(document) || ++fois > 30) return recharger();
  const { start } = await import(document.querySelector("script[type=module][src*='facile.js']").src);
  // Vide, il n'affiche rien : l'ancien écran reste jusqu'à ce que le nouveau soit prêt.
  const neuf = document.createElement("facile-island");
  Object.assign(neuf.dataset, { component: "app" + fois, src: venue.dataset.src, props: venue.dataset.props || "{}" });
  const pret = new Promise((oui, non) => {
    new MutationObserver((_, vu) => (vu.disconnect(), oui())).observe(neuf, { attributes: true, attributeFilter: ["data-live"] });
    setTimeout(non, 5000);
  });
  ici.after(neuf);
  const place = scrollY;
  start(document);
  await pret;
  // Ce que l'ancien attendait encore ne doit plus rien écrire.
  ici.__island.apply = () => {};
  ici.__island.eventsDrop();
  ici.__island.socketDrop();
  ici.remove();
  document.title = page.title;
  document.documentElement.lang = page.documentElement.lang;
  const styles = [document, page].map((d) => [...d.head.querySelectorAll("style")]);
  styles[0].forEach((s, i) => styles[1][i] && s.textContent !== styles[1][i].textContent && (s.textContent = styles[1][i].textContent));
  scrollTo(0, place);
}

// Les outils remettent un état d'avant de la même façon.
window.ryflowChanger = () => changer().catch(recharger);

setInterval(async () => {
  if (occupe) return;
  occupe = true;
  try {
    const maintenant = await (await fetch("/_ryflow_dev", { cache: "no-store" })).text();
    if (avant !== null && maintenant !== avant) await changer().catch(recharger);
    avant = maintenant;
  } catch (_) {}
  occupe = false;
}, 100);
