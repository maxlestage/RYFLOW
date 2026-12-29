// Mesure ce que le cahier des charges demande à une application, dans Chromium.
//   node essais/vitesse.mjs [FREIN]      FREIN ralentit le processeur : 4 pour un téléphone modeste
import { chromium } from "playwright";
import { servir } from "./sert.mjs";

const frein = Number(process.argv[2] ?? 1);
const rang = (liste, part) => [...liste].sort((a, b) => a - b)[Math.min(liste.length - 1, Math.floor(liste.length * part))];
const lieu = await servir(new URL("../exemples/taches/build/web/", import.meta.url).pathname);
const navigateur = await chromium.launch();
const ouvrir = async () => {
  const contexte = await navigateur.newContext({ viewport: { width: 375, height: 700 }, serviceWorkers: "block" });
  const page = await contexte.newPage();
  if (frein > 1) await (await contexte.newCDPSession(page)).send("Emulation.setCPUThrottlingRate", { rate: frein });
  await page.addInitScript(() => {
    addEventListener("DOMContentLoaded", () => {
      const ile = document.querySelector("facile-island");
      new MutationObserver(() => (window.pret ??= performance.now())).observe(ile, { attributes: true, attributeFilter: ["data-live"] });
    });
  });
  await page.goto(lieu.adresse);
  await page.waitForSelector("facile-island[data-live]");
  await page.waitForTimeout(200);
  return page;
};
const image = [], pret = [];
for (let i = 0; i < 12; i++) {
  const page = await ouvrir();
  const [a, b] = await page.evaluate(() => [performance.getEntriesByName("first-contentful-paint")[0]?.startTime ?? 0, window.pret]);
  image.push(a);
  pret.push(b);
  await page.context().close();
}
const page = await ouvrir();
const [calcul, reponse] = await page.evaluate(async () => {
  const calcul = [], reponse = [];
  for (let i = 0; i < 60; i++) {
    const debut = performance.now();
    document.querySelector(".r-glass input[type=checkbox]").click();
    calcul.push(performance.now() - debut);
    await new Promise((f) => requestAnimationFrame(() => setTimeout(f)));
    reponse.push(performance.now() - debut);
    await new Promise((f) => setTimeout(f, 40));
  }
  return [calcul, reponse];
});
await navigateur.close();
lieu.fermer();
const lignes = [["Première image", image, null], ["Moteur prêt", pret, 100], ["Mise à jour d'un composant", calcul, 8], ["Réponse affichée", reponse, 50]];
console.log(`Processeur ralenti ${frein} fois, 95e centile :`);
for (const [nom, liste, but] of lignes) console.log(`  ${nom} : ${rang(liste, 0.95).toFixed(1)} ms${but ? ` (objectif ${but} ms${rang(liste, 0.95) <= but ? ", tenu" : ", manqué"})` : ""}`);
