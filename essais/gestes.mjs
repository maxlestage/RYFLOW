// Les gestes d'un téléphone, au doigt, dans Chromium : glisser une ligne et agir, tirer pour
// actualiser, tirer une fenêtre vers le bas. Rien ne doit déplacer la page de côté.
//   node essais/gestes.mjs CHEMIN_DE_RYFLOW
import { chromium } from "playwright";
import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { servir } from "./sert.mjs";

const ryflow = resolve(process.argv[2] ?? "../target/release/ryflow"), dossier = mkdtempSync(join(tmpdir(), "gestes-")), projet = join(dossier, "Messages");
execFileSync(ryflow, ["new", "Messages"], { cwd: dossier });
writeFileSync(join(projet, "src/app.ry"), `use ryflow/ui
use ryflow/net
use ryflow/time

fn init() = {lignes: (1..60) |> map(fn(i) = "Message {i}") neuf: 0 charge: false ouverte: false}
fn act(etat action valeur) = match action
  "actualiser" -> net.with({..etat charge: true} [time.later(0.6 "arrive")])
  "arrive" -> {..etat charge: false neuf: etat.neuf + 1 lignes: ["Nouveau {etat.neuf + 1}"] + etat.lignes}
  "jeter" -> {..etat lignes: etat.lignes |> filter(fn(l) = l != valeur)}
  "ouvrir" -> {..etat ouverte: true}
  _ -> {..etat ouverte: false}
end
fn view(etat) = ui.column({gap: 16} [
  ui.nav_bar("Messages" [ui.button("Écrire") |> ui.icon("edit") |> ui.compact() |> ui.on_press("ouvrir")])
  ui.refresh("Actualiser" etat.charge) |> ui.on_press("actualiser")
  ui.list(etat.lignes |> map(fn(l) = ui.swipe(ui.paragraph(l) [ui.button("Jeter") |> ui.icon("trash") |> ui.on_press("jeter" l)])))
  ..(if etat.ouverte then [ui.dialog("Écrire" [ui.field("À" "") ui.button("Envoyer") |> ui.on_press("fermer")]) |> ui.on_close("fermer")] else [])
])
`);
execFileSync(ryflow, ["build"], { cwd: projet });
const lieu = await servir(join(projet, "build/web/"));
const erreurs = [], dit = (nom, ok, vu = "") => (console.log(ok ? "✓" : "✗", nom), ok || erreurs.push(`${nom} ${JSON.stringify(vu)}`));
const navigateur = await chromium.launch();
try {
  const contexte = await navigateur.newContext({ viewport: { width: 375, height: 700 }, hasTouch: true, isMobile: true });
  const page = await contexte.newPage(), doigt = await contexte.newCDPSession(page), attendre = (ms) => page.waitForTimeout(ms);
  page.setDefaultTimeout(10000);
  page.on("pageerror", (e) => erreurs.push(String(e)));
  const poser = (type, x, y) => doigt.send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ x, y }] });
  const glisser = async (x, y, X, Y) => {
    await poser("touchStart", x, y);
    for (let i = 1; i <= 10; i++) await poser("touchMove", x + ((X - x) * i) / 10, y + ((Y - y) * i) / 10), await attendre(16);
    await poser("touchEnd");
  };
  await page.goto(lieu.adresse);
  await page.waitForSelector("[data-live]");
  await attendre(500);
  const ligne = page.locator(".r-swipe").nth(1), place = await ligne.boundingBox(), decale = () => ligne.evaluate((e) => Math.round(e.scrollLeft));
  await glisser(300, place.y + 20, 100, place.y + 20);
  await attendre(600);
  dit("une ligne glisse et reste ouverte", (await decale()) > 60, await decale());
  dit("la page, elle, ne bouge pas de côté", (await page.evaluate(() => scrollX + document.documentElement.scrollWidth)) === 375);
  await ligne.getByRole("button", { name: "Jeter" }).tap();
  await attendre(600);
  dit("son bouton agit, et la suivante est fermée", !(await page.innerText("main")).includes("Message 2\n") && (await decale()) === 0, await decale());
  await glisser(180, 200, 184, 480);
  dit("tirer l'écran l'actualise", (await page.getByText("Nouveau 1").waitFor(), true));
  await attendre(500);
  await glisser(180, 200, 182, 228);
  await attendre(900);
  dit("un petit geste ne lance rien", !(await page.innerText("main")).includes("Nouveau 2"));
  await page.getByRole("button", { name: "Écrire" }).tap();
  const fenetre = page.locator(".r-dialog");
  await fenetre.waitFor();
  await attendre(500);
  const haut = (await fenetre.boundingBox()).y;
  await glisser(180, haut + 20, 182, haut + 55);
  await attendre(600);
  dit("une fenêtre tirée à demi revient", Math.abs((await fenetre.boundingBox()).y - haut) < 2);
  await glisser(180, haut + 20, 182, haut + 230);
  await fenetre.waitFor({ state: "detached" });
  dit("tirée jusqu'en bas, elle se ferme", true);
} catch (e) {
  erreurs.push(String(e.stack).split("\n").slice(0, 6).join(" "));
} finally {
  await navigateur.close();
  lieu.fermer();
}
console.log(erreurs.length ? erreurs.join("\n") : "Les gestes marchent");
process.exit(erreurs.length ? 1 : 0);
