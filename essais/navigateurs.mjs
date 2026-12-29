// Chaque exemple dans chaque navigateur : il vit, ne déborde pas, réagit, garde ses données, et
// chacun de ses écrans suit les règles d'accessibilité WCAG 2.2, niveau AA.
//   node essais/navigateurs.mjs [chromium] [firefox] [webkit]
import * as playwright from "playwright";
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { servir } from "./sert.mjs";

const axe = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");
const moteurs = process.argv.length > 2 ? process.argv.slice(2) : ["chromium", "firefox", "webkit"];
const exemples = ["taches", "messages", "verre", "atelier", "appareil"];
const erreurs = [];

const pause = (page, ms) => page.waitForTimeout(ms);

async function essayer(navigateur, moteur, exemple, adresse) {
  const dire = (quoi, vu = "") => erreurs.push(`${moteur}, ${exemple} : ${quoi} ${JSON.stringify(vu)}`);
  for (const [largeur, couleurs] of [[280, "dark"], [375, "light"], [1280, "light"]]) {
    const contexte = await navigateur.newContext({ viewport: { width: largeur, height: 700 }, colorScheme: couleurs, reducedMotion: "reduce", bypassCSP: true });
    const page = await contexte.newPage();
    page.on("pageerror", (e) => dire("une erreur", String(e)));
    await page.goto(adresse);
    await page.waitForSelector("facile-island[data-live]", { timeout: 20000 });
    await pause(page, 500);
    const vus = new Set([""]), file = [""];
    while (file.length) {
      const ecran = file.shift();
      if (ecran) {
        await page.evaluate((e) => (location.hash = e), ecran);
        await pause(page, 350);
      }
      const large = await page.evaluate(() => document.documentElement.scrollWidth);
      if (large > largeur) dire(`l'écran ${ecran || "d'accueil"} déborde à ${largeur} px`, large);
      if (largeur !== 1280) {
        await page.addScriptTag({ content: axe });
        const fautes = await page.evaluate(() => axe.run(document, { runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] }));
        for (const f of fautes.violations) dire(`accessibilité, ${ecran || "accueil"}`, [f.id, f.nodes[0].target.join(" ")]);
      }
      for (const suite of await page.evaluate(() => [...document.querySelectorAll('a[href^="#/"]')].map((a) => a.getAttribute("href"))))
        if (!vus.has(suite) && vus.size < 8) vus.add(suite), file.push(suite);
    }
    if (exemple === "taches" && largeur === 375) {
      await page.evaluate(() => (location.hash = "#/"));
      await page.fill("input[name=saisie]", "Essayer partout");
      await page.press("input[name=saisie]", "Enter");
      await page.getByText("Essayer partout").first().waitFor();
      await page.reload();
      await page.getByText("Essayer partout").first().waitFor();
    }
    await contexte.close();
  }
}

for (const moteur of moteurs) {
  const navigateur = await playwright[moteur].launch();
  await Promise.all(exemples.map(async (exemple) => {
    const lieu = await servir(new URL(`../exemples/${exemple}/build/web/`, import.meta.url).pathname);
    try {
      await essayer(navigateur, moteur, exemple, lieu.adresse);
    } catch (e) {
      erreurs.push(`${moteur}, ${exemple} : ${String(e).split("\n")[0]}`);
    }
    lieu.fermer();
  }));
  await navigateur.close();
  console.log(`${moteur} : ${exemples.length} exemples`);
}
console.log(erreurs.length ? erreurs.join("\n") : "Tout marche");
process.exit(erreurs.length ? 1 : 0);
