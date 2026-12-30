// Plusieurs applications dans une même page, comme le Studio et son aperçu : chacune doit
// démarrer. WebKit oubliait d'en rendre quelques-unes sur cent.
//   node essais/moteurs.mjs [webkit|firefox|chromium]      (l'exemple `taches` construit)
import * as playwright from "playwright";
import { fileURLToPath } from "node:url";
import { servir } from "./sert.mjs";

const lieu = await servir(fileURLToPath(new URL("../exemples/taches/build/web", import.meta.url)));
const navigateur = await playwright[process.argv[2] ?? "webkit"].launch();
const page = await navigateur.newPage();
// Une page vide du même lieu, d'où l'on voit dans les cadres.
await page.route("**/vide.html", (route) => route.fulfill({ contentType: "text/html", body: "<!doctype html><body>" }));
await page.goto(`${lieu.adresse}vide.html`);
const vu = await page.evaluate(async (adresse) => {
  const temps = [];
  let bloquees = 0;
  const une = () =>
    new Promise((fini) => {
      const cadre = document.createElement("iframe"), debut = performance.now();
      cadre.src = `${adresse}?${Math.random()}`;
      document.body.append(cadre);
      const voir = setInterval(() => {
        const vit = cadre.contentDocument?.querySelector("[data-live]"), ms = performance.now() - debut;
        if (!vit && ms < 25000) return;
        clearInterval(voir);
        vit ? temps.push(Math.round(ms)) : bloquees++;
        cadre.remove();
        fini();
      }, 25);
    });
  let reste = 60;
  await Promise.all(Array.from({ length: 5 }, async () => {
    while (reste-- > 0) await une();
  }));
  return { vivantes: temps.length, bloquees, max: Math.max(...temps) };
}, `${lieu.adresse}index.html`);
console.log(JSON.stringify(vu));
await navigateur.close();
lieu.fermer();
process.exit(vu.vivantes === 60 && !vu.bloquees ? 0 : 1);
