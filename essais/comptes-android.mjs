// L'exemple « comptes », dans un vrai Android, avec son serveur : la connexion passe par l'hôte
// natif, et tient quand on ferme l'application.
//   node essais/comptes-android.mjs       (l'application installée ; le serveur sur le port 8098)
import { _android as android } from "playwright-core";
import { execFileSync } from "node:child_process";

const ID = "app.comptes";
const adb = (...mots) => execFileSync("adb", mots, { encoding: "utf8", timeout: 40000 });
const attendre = (ms) => new Promise((f) => setTimeout(f, ms));
setTimeout(() => (console.log("✗ l'essai est bloqué"), process.exit(1)), 420000).unref();
const erreurs = [];
const dit = (nom, ok, vu = "") => (console.log(ok ? "✓" : "✗", nom, ok ? "" : JSON.stringify(vu)), ok || erreurs.push(nom));

let appareil;
const ouvrir = async () => {
  adb("shell", "am", "force-stop", ID);
  adb("shell", "am", "start", "-n", `${ID}/app.ryflow.hote.Application`);
  for (let i = 0; ; i++) {
    try {
      await appareil?.close().catch(() => {});
      [appareil] = await android.devices();
      appareil.setDefaultTimeout(20000);
      const page = await (await appareil.webView({ pkg: ID })).page();
      page.setDefaultTimeout(20000);
      await page.waitForSelector("[data-live]");
      return page;
    } catch (e) {
      if (i === 4) throw e;
      await attendre(3000);
    }
  }
};
const titre = async (page, mot) => {
  await page.locator("h1", { hasText: mot }).waitFor().catch(() => {});
  const vu = await page.locator("h1").first().innerText();
  return [vu.includes(mot), vu, await page.innerText("main")];
};

adb("reverse", "tcp:8098", "tcp:8098");
adb("shell", "pm", "clear", ID);
let page = await ouvrir(), vu = await titre(page, "Se connecter");
dit("une personne inconnue arrive à la connexion", vu[0], vu);
await page.click('a:has-text("Créer un compte")');
await page.fill("#nom", "Ana");
await page.fill("#email", `ana${Date.now()}@exemple.fr`);
await page.fill("#secret", "une phrase bien longue");
await page.click("#valider");
vu = await titre(page, "Bonjour Ana");
dit("elle s'inscrit, et la voilà connectée", vu[0], vu);
await page.fill("#texte", "Du pain");
await page.click("#ajouter");
await page.getByText("Du pain", { exact: true }).waitFor().catch(() => {});
dit("sa note est chez elle", (await page.innerText("main")).includes("Du pain"));
page = await ouvrir();
vu = await titre(page, "Bonjour Ana");
await page.getByText("Du pain", { exact: true }).waitFor().catch(() => {});
dit("fermée puis rouverte, elle est toujours connectée", vu[0] && (await page.innerText("main")).includes("Du pain"), vu);
await page.click("#sortir");
await titre(page, "Se connecter");
page = await ouvrir();
vu = await titre(page, "Se connecter");
dit("sortie, elle le reste", vu[0], vu);
console.log(erreurs.length ? `${erreurs.length} échec(s)` : "Les comptes marchent sur Android");
process.exit(erreurs.length ? 1 : 0);
