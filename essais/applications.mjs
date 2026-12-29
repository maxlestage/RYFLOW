// Une application entière, dans les trois navigateurs : des comptes et leurs notes, avec un
// serveur FACILE ; la base et le coffre de deux applications reçues par lien, chacune chez elle.
//   node essais/applications.mjs        (les exemples `comptes` et `apercu` construits)
import * as playwright from "playwright";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import { servir } from "./sert.mjs";

const ici = (chemin) => fileURLToPath(new URL(chemin, import.meta.url));
const code = `use ryflow/ui
use ryflow/net
use ryflow/device
use ryflow/base

fn init() = net.with({n: 0 secret: "?"} [base.total("notes" "compte") device.reveal("mot" "lu")])
fn act(etat action valeur) = match action
  "ajouter" -> net.with(etat [base.store("notes" "n{etat.n}" {t: "x"} "ajoutee")])
  "ajoutee" -> net.with(etat [base.total("notes" "compte")])
  "compte" -> {..etat n: unwrap_or(valeur 99)}
  "cacher" -> net.with(etat [device.hide("mot" "sésame" "cache")])
  "cache" -> net.with(etat [device.reveal("mot" "lu")])
  _ -> {..etat secret: match valeur
    Ok(t) -> t
    Err(r) -> r
  end}
end
fn view(etat) = ui.column({gap: 16} [
  ui.heading("Notes {etat.n} secret {etat.secret}")
  ui.button("Ajouter") |> ui.on_press("ajouter")
  ui.button("Cacher") |> ui.on_press("cacher")
])
`;
const paquet = (nom, code) => Buffer.from(JSON.stringify([nom, code])).toString("base64url");
// En production, le cookie est `Secure` : Safari le refuse en http, même sur cette machine.
const facile = spawn("facile", ["serve", ici("../exemples/comptes/build/server")], { stdio: "ignore", env: { ...process.env, PORT: "4310", FACILE_ENV: "development", APP_KEY: "une cle pour cet essai seulement, bien longue" } });
const apercu = await servir(ici("../exemples/apercu/build/web"));
const erreurs = [];

for (const moteur of ["chromium", "firefox", "webkit"]) {
  let navigateur, etape = "ouvrir";
  try {
    navigateur = await playwright[moteur].launch();
    const ouvrir = async () => {
      const page = await (await navigateur.newContext({ viewport: { width: 375, height: 700 } })).newPage();
      page.setDefaultTimeout(20000);
      page.on("pageerror", (e) => erreurs.push(`${moteur} : ${e}`));
      return page;
    };
    const titre = (page, texte) => page.locator("h1", { hasText: texte }).waitFor();

    etape = "s'inscrire";
    const page = await ouvrir(), qui = `${moteur}@exemple.fr`;
    for (let i = 0; ; i++) {
      try {
        await page.goto("http://localhost:4310/");
        break;
      } catch (e) {
        if (i > 40) throw e;
        await new Promise((f) => setTimeout(f, 250));
      }
    }
    await titre(page, "Se connecter");
    await page.getByText("Créer un compte").click();
    await page.fill("#nom", "Ana");
    await page.fill("#email", qui);
    await page.fill("#secret", "une phrase bien longue");
    await page.click("#valider");
    await titre(page, "Bonjour Ana");
    etape = "noter, puis recharger";
    await page.fill("#texte", "Du pain");
    await page.press("#texte", "Enter");
    await page.getByText("Du pain", { exact: true }).waitFor();
    await page.reload();
    await page.getByText("Du pain", { exact: true }).waitFor();
    etape = "sortir";
    await page.click("#sortir");
    await titre(page, "Se connecter");
    etape = "un mauvais mot de passe";
    await page.fill("#email", qui);
    await page.fill("#secret", "pas la bonne du tout");
    await page.click("#valider");
    await page.locator("#raison", { hasText: "incorrect" }).waitFor();

    const essai = await ouvrir();
    const aller = async (nom, code) => {
      await essai.goto("about:blank");
      await essai.goto(`${apercu.adresse}#/app/0/${paquet(nom, code)}`);
    };
    etape = "la base et le coffre";
    await aller("Un", code);
    await titre(essai, "Notes 0 secret missing");
    await essai.getByRole("button", { name: "Ajouter" }).click();
    await titre(essai, "Notes 1");
    await essai.getByRole("button", { name: "Cacher" }).click();
    await titre(essai, "secret sésame");
    await aller("Un", code);
    await titre(essai, "Notes 1 secret sésame");
    etape = "une autre application ne voit rien";
    await aller("Deux", code);
    await titre(essai, "Notes 0 secret missing");
    etape = "un autre code ne lit pas le secret";
    await aller("Un", `${code}\n# autre\n`);
    await titre(essai, "Notes 1 secret missing");
    console.log("✓", moteur);
  } catch (e) {
    console.log("✗", moteur, etape);
    erreurs.push(`${moteur}, ${etape} : ${String(e).split("\n")[0]}`);
  } finally {
    await navigateur?.close();
  }
}
facile.kill("SIGINT");
apercu.fermer?.();
console.log(erreurs.length ? erreurs.join("\n") : "Les applications marchent");
process.exit(erreurs.length ? 1 : 0);
