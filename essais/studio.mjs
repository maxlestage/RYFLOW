// Le Studio, dans Chromium : choisir, régler, ajouter, glisser, annuler, coder, colorer. Chaque
// geste se vérifie dans le fichier du projet, et rien ne s'ouvre à un autre site.
//   node essais/studio.mjs CHEMIN_DE_RYFLOW
import { chromium } from "playwright";
import { spawn, execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { get } from "node:http";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const ryflow = resolve(process.argv[2] ?? "../target/release/ryflow"), dossier = mkdtempSync(join(tmpdir(), "studio-")), port = 4300;
execFileSync(ryflow, ["new", "Essai"], { cwd: dossier });
const projet = join(dossier, "Essai"), fichier = join(projet, "src/app.ry"), manifeste = join(projet, "project.ryflow");
writeFileSync(fichier, `use ryflow/ui

fn init() = {touches: 0}

fn act(etat _action _valeur) = {touches: etat.touches + 1}

fn view(etat) = ui.column({gap: 20} [
  ui.heading("Bonjour")
  # Un mot d'accueil
  ui.paragraph("Votre première application.")
  ..(if etat.touches > 2 then [ui.badge("Trois")] else [])
])
`);
const lire = () => readFileSync(fichier, "utf8"), depart = lire();
const erreurs = [];
const dit = (nom, ok, vu = "") => (console.log(ok ? "✓" : "✗", nom), ok || erreurs.push(`${nom} ${JSON.stringify(vu)}`));

const studio = spawn(ryflow, ["studio", "--port", String(port)], { cwd: projet, stdio: "ignore" });
const navigateur = await chromium.launch();
try {
  const page = await navigateur.newPage({ viewport: { width: 1280, height: 860 } });
  page.setDefaultTimeout(15000);
  page.on("pageerror", (e) => erreurs.push(String(e)));
  for (let i = 0; ; i++) {
    try {
      await page.goto(`http://localhost:${port}/`);
      break;
    } catch (e) {
      if (i > 60) throw e;
      await new Promise((f) => setTimeout(f, 200));
    }
  }
  const apercu = page.frameLocator("#apercu"), titre = (texte) => apercu.locator("h1", { hasText: texte });
  const fait = (nom) => page.waitForFunction((n) => document.getElementById("annuler").title.includes(n), nom);
  await titre("Bonjour").click();
  await page.locator('[data-cle="p-text"]').fill("Écrit au Studio");
  await titre("Écrit au Studio").waitFor();
  dit("un texte change dans le code", lire() === depart.replace("Bonjour", "Écrit au Studio"), lire());
  await page.click("#annuler");
  await titre("Bonjour").waitFor();
  dit("annuler rend le fichier d'avant", lire() === depart, lire());

  await page.locator("[data-genre=slider]").scrollIntoViewIfNeeded();
  const slider = await page.locator("[data-genre=slider]").boundingBox(), cible = await titre("Bonjour").boundingBox();
  await page.mouse.move(slider.x + 20, slider.y + 12);
  await page.mouse.down();
  await page.mouse.move(cible.x + 60, cible.y + cible.height * 0.8, { steps: 12 });
  await page.waitForTimeout(300);
  await page.mouse.up();
  await apercu.locator(".r-slider").waitFor();
  dit("un composant glissé se pose là où on le lâche", /ui\.heading\("Bonjour"\)\s+ui\.slider\(/.test(lire()), lire());
  dit("le reste du code est intact", lire().includes("# Un mot d'accueil") && lire().includes("..(if etat.touches > 2 then [ui.badge(\"Trois\")] else [])"), lire());

  await page.waitForTimeout(500);
  const pose = await apercu.locator(".r-slider").boundingBox(), haut = await titre("Bonjour").boundingBox();
  await page.mouse.move(pose.x + 30, pose.y + 10);
  await page.mouse.down();
  await page.mouse.move(pose.x + 34, pose.y - 6, { steps: 4 });
  await page.mouse.move(haut.x + 40, haut.y + 3, { steps: 6 });
  await page.waitForTimeout(200);
  await page.mouse.up();
  await fait("Déplacer");
  dit("il se déplace dans l'aperçu", lire().indexOf("ui.slider(") < lire().indexOf("ui.heading("), lire());

  await page.locator(".sections").getByRole("button", { name: "Thème" }).click();
  await page.locator('[data-cle="lightaccent"]').evaluate((e) => ((e.value = "#c2185b"), e.dispatchEvent(new Event("change", { bubbles: true }))));
  await fait("Thème");
  dit("une couleur va dans project.ryflow", readFileSync(manifeste, "utf8").includes('accent = "#c2185b"'));

  await page.locator(".sections").getByRole("button", { name: "Code" }).click();
  const code = page.locator("#code"), juste = await code.inputValue();
  await code.fill(juste.replace("fn view(", "fn view(("));
  await page.locator("#faute:not([hidden])").waitFor();
  await code.fill(juste);
  await page.locator("#faute").waitFor({ state: "hidden" });
  dit("une faute se dit, puis s'en va", true);

  const mot = /content="([0-9a-f]{32})"/.exec(await (await fetch(`http://localhost:${port}/`)).text())[1];
  const code_de = async (chemin, entetes) => (await fetch(`http://localhost:${port}${chemin}`, { headers: entetes })).status;
  dit("sans le mot de la page, rien ne répond", (await code_de("/api/projet", {})) === 403);
  let dehors = [];
  for (const chemin of ["../../etc/passwd", ".env", "build/web/index.html", "/etc/passwd"]) dehors.push(await code_de(`/api/fichier?chemin=${encodeURIComponent(chemin)}`, { "x-ryflow": mot }));
  dit("aucun fichier hors du projet", dehors.every((c) => c === 422), dehors);
  const autre = await new Promise((f) => get({ port, path: "/", headers: { host: "ailleurs.exemple" } }, (r) => f(r.statusCode)));
  dit("un autre nom de machine est refusé", autre === 421, autre);
} catch (e) {
  erreurs.push(String(e.stack).split("\n").slice(0, 6).join(" "));
} finally {
  studio.kill("SIGINT");
  await navigateur.close();
}
console.log(erreurs.length ? erreurs.join("\n") : "Le Studio marche");
process.exit(erreurs.length ? 1 : 0);
