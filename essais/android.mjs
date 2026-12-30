// L'exemple « appareil », dans un vrai Android : chaque capacité, par son hôte natif.
//   node essais/android.mjs DOSSIER_DES_CAPTURES [MISES_À_JOUR]      (un émulateur ou un téléphone branché, l'application installée)
import { _android as android } from "playwright-core";
import { execFile, execFileSync } from "node:child_process";
import { readFile, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join, normalize } from "node:path";

const ID = "app.ryflow.appareil", ou = process.argv[2] ?? ".";
// Rien n'attend sans fin : une commande a 40 secondes, une étape 90, et tout l'essai 10 minutes.
const adb = (...mots) => execFileSync("adb", mots, { encoding: "utf8", timeout: 40000, maxBuffer: 1 << 26 });
const borne = (nom, promesse, ms = 90000) => {
  let minuterie;
  return Promise.race([promesse, new Promise((_, non) => (minuterie = setTimeout(() => non(new Error(`${nom} : rien après ${ms / 1000} s`)), ms)))]).finally(() => clearTimeout(minuterie));
};
setTimeout(() => (console.log("✗ l'essai est bloqué"), process.exit(1)), 600000).unref();
const attendre = (ms) => new Promise((f) => setTimeout(f, ms));
const erreurs = [];
const dit = (nom, ok, vu) => {
  console.log(ok ? "✓" : "✗", nom, ok ? "" : JSON.stringify(vu));
  if (!ok) erreurs.push(nom);
};

// Relancée, l'application a une page neuve : on se reconnecte jusqu'à la tenir.
let appareil;
const ouvrir = async () => {
  adb("shell", "am", "force-stop", ID);
  adb("shell", "am", "start", "-n", `${ID}/app.ryflow.hote.Application`);
  for (let i = 0; ; i++) {
    try {
      await borne("fermer", appareil?.close(), 10000).catch(() => {});
      [appareil] = await android.devices();
      appareil.setDefaultTimeout(20000);
      const page = await borne("la page", appareil.webView({ pkg: ID }).then((vue) => vue.page()));
      page.setDefaultTimeout(20000);
      await page.waitForSelector("[data-live]");
      await attendre(1500);
      return page;
    } catch (e) {
      if (i === 4) throw e;
      await attendre(3000);
    }
  }
};
// Tant que rien n'est accordé, l'application doit le dire.
adb("shell", "pm", "clear", ID);
let page = await ouvrir();
const badges = () => page.locator(".r-badge").allInnerTexts();
let vu = await badges();
dit("les permissions sont à demander", vu.filter((t) => t === "À demander").length === 3, vu);
// Sans vraie carte graphique, le verre est opaque : on le dit, pour savoir ce que cet essai couvre.
console.log("  verre :", await page.evaluate(() => (document.documentElement.dataset.glass === "false" ? "opaque, sans carte graphique" : "dessiné")));
writeFileSync(`${ou}/android-1.png`, await borne("photographier", appareil.screenshot()));

for (const nom of ["ACCESS_COARSE_LOCATION", "ACCESS_FINE_LOCATION", "POST_NOTIFICATIONS", "RECORD_AUDIO"]) adb("shell", "pm", "grant", ID, `android.permission.${nom}`);
adb("shell", "settings", "put", "secure", "location_mode", "3");
adb("emu", "geo", "fix", "2.3522", "48.8566");
page = await ouvrir();
vu = await badges();
dit("les permissions accordées se voient", !vu.includes("À demander"), vu);
const demande = async (bouton, reponse) => {
  await page.click(bouton);
  await page.waitForSelector(reponse, { timeout: 40000 });
  return page.innerText(reponse);
};
await page.click("#reussi");
// Un vrai récepteur donne sa position sans arrêt.
const satellites = setInterval(() => execFile("adb", ["emu", "geo", "fix", "2.3522", "48.8566"], { timeout: 5000 }, () => {}), 1000);
dit("se situer", /48\.8\d, 2\.3\d/.test((vu = await demande("#situer", "#dit_locate"))), vu);
clearInterval(satellites);
dit("copier", /Copié/.test((vu = await demande("#copier", "#dit_copy"))), vu);
dit("enregistrer", /Écoutez/.test((vu = await demande("#enregistrer", "#dit_record"))), vu);
dit("prévenir", /prévu/.test((vu = await demande("#prevenir", "#dit_notify"))), vu);
await attendre(1000);
vu = adb("shell", "dumpsys", "notification", "--noredact");
dit("la notification est là", vu.includes(`pkg=${ID}`) && vu.includes("C'est l'heure."), "absente");
dit("un secret va au coffre et en revient", /paillasson/.test((vu = await demande("#ranger", "#dit_vault"))), vu);
dit("la base garde cent notes", /100/.test((vu = await demande("#garder", "#dit_base"))), vu);
dit("il sait où il est", /Android \d+.*android/.test((vu = await page.innerText("#info"))), vu);
// Un émulateur sans code ne peut rien prouver : il doit le dire, et ne pas laisser passer.
dit("sans code, rien ne se déverrouille", /ne sait pas/.test((vu = await demande("#deverrouiller", "#dit_unlock"))), vu);
await page.click("#plus_tard");
await attendre(1000);
vu = adb("shell", "dumpsys", "alarm");
dit("le rappel est prévu", vu.includes(ID), "absent");

// Un lien ouvre son écran, et le geste Retour revient.
adb("shell", "am", "start", "-a", "android.intent.action.VIEW", "-d", `${ID}:/rappel`);
await attendre(1500);
vu = await page.innerText("main");
dit("un lien ouvre son écran", vu.includes("Vous venez de la notification."), vu);
adb("shell", "input", "keyevent", "KEYCODE_BACK");
await attendre(1500);
vu = await page.innerText("main");
dit("Retour revient à l'écran d'avant", vu.includes("Vibrer"), vu.slice(0, 200));

// Partir et revenir.
await page.click("#attendre");
await attendre(1500);
adb("shell", "input", "keyevent", "KEYCODE_HOME");
await attendre(2500);
adb("shell", "am", "start", "-n", `${ID}/app.ryflow.hote.Application`);
const revenu = await page.waitForSelector("#dit_resumed").then(() => true, () => false);
dit("revenir", revenu, revenu || (await borne("lire", page.evaluate(() => [document.visibilityState, document.querySelector("main").innerText.slice(-300)])).catch(String)));
vu = await borne("mesurer", page.evaluate(() => [document.documentElement.scrollWidth, innerWidth]));
dit("rien ne dépasse", vu[0] === vu[1], vu);
writeFileSync(`${ou}/android-2.png`, await borne("photographier", appareil.screenshot()));
await page.click("#partager");
await attendre(2500);
writeFileSync(`${ou}/android-3.png`, await borne("photographier", appareil.screenshot()));
vu = adb("shell", "dumpsys", "activity", "activities");
dit("le menu Partager s'ouvre", /ChooserActivity|ResolverActivity|intentresolver/.test(vu), "fermé");
adb("shell", "input", "keyevent", "KEYCODE_BACK");

// Ce que le système montre par-dessus l'application : on y touche ce qu'une personne y toucherait.
const ecran = () => {
  try {
    adb("shell", "uiautomator", "dump", "/sdcard/ecran.xml");
    return [...adb("shell", "cat", "/sdcard/ecran.xml").matchAll(/<node [^>]*>/g)].map(([n]) => {
      const de = (nom) => new RegExp(` ${nom}="([^"]*)"`).exec(n)?.[1] ?? "";
      return { mots: `${de("text")} ${de("content-desc")}`.trim(), paquet: de("package"), actif: de("enabled") === "true", bornes: de("bounds").match(/\d+/g)?.map(Number) };
    });
  } catch {
    return [];
  }
};
const toucher = async (motif) => {
  let avant = "";
  for (let i = 0; i < 15; i++) {
    const la = ecran().find((n) => motif.test(n.mots) && n.actif && n.paquet !== ID && n.bornes);
    // Une fenêtre qui s'ouvre bouge encore : on ne touche que ce qui est resté à sa place.
    const ici = la ? la.bornes.join() : "";
    if (la && ici === avant) {
      const [g, h, d, b] = la.bornes;
      adb("shell", "input", "tap", String((g + d) >> 1), String((h + b) >> 1));
      return true;
    }
    avant = ici;
    await attendre(700);
  }
  console.log("  à l'écran :", ecran().map((n) => n.mots).filter(Boolean).join(" | ").slice(0, 600));
  return false;
};
const reponse = async (ou, motif) => {
  await page.waitForFunction(([o, m]) => new RegExp(m).test(document.querySelector(o)?.innerText ?? ""), [ou, motif.source], { polling: 200, timeout: 20000 }).catch(() => {});
  return (await page.locator(ou).count()) ? page.innerText(ou) : "rien";
};
page = await ouvrir();
adb("shell", "rm -f /sdcard/Download/ryflow*.txt");
await page.click("#donner");
await toucher(/^(save|enregistrer)$/i);
vu = [await reponse("#dit_file", /Rangé/), adb("shell", "cat /sdcard/Download/ryflow*.txt 2>&1 || true")];
dit("un fichier se range où l'on veut", /Rangé/.test(vu[0]) && vu[1].includes("RYTHME"), vu);
await page.click("#choisir");
await toucher(/^ryflow.*[.]txt/i);
vu = await reponse("#dit_file", /ryflow.*txt/);
dit("il se rouvre dans l'application", /ryflow.*txt/.test(vu), vu);
await page.click("#donner");
await attendre(2500);
adb("shell", "input", "keyevent", "KEYCODE_BACK");
vu = await reponse("#dit_file", /Annulé/);
dit("renoncer à ranger se dit", /Annulé/.test(vu), vu);
const carnet = "content://com.android.contacts";
adb("shell", `content insert --uri ${carnet}/raw_contacts --bind account_type:n: --bind account_name:n:`);
const fiche = [...adb("shell", `content query --uri ${carnet}/raw_contacts --projection _id`).matchAll(/_id=(\d+)/g)].at(-1)?.[1];
for (const [genre, champ, valeur] of [["name", "data1", "Zoe Essai"], ["phone_v2", "data1", "0601020304"]]) {
  adb("shell", `content insert --uri ${carnet}/data --bind raw_contact_id:i:${fiche} --bind mimetype:s:vnd.android.cursor.item/${genre} --bind ${champ}:s:'${valeur}'`);
}
const choisir = async () => {
  await page.click("#presenter");
  await toucher(/Zoe Essai/);
  return reponse("#dit_contact", /Zoe|Annulé/);
};
vu = await choisir();
if (/Annulé/.test(vu)) {
  // À sa toute première ouverture, l'application Contacts demande ses permissions, se relance, et perd la question.
  console.log("  Contacts s'ouvrait pour la première fois : on recommence");
  await attendre(1500);
  vu = await choisir();
}
dit("on choisit une personne, sans donner tout le carnet", /Zoe Essai.*06/.test(vu), vu);

// Dix allers-retours de suite : rien ne se fige, et l'écran répond toujours.
page = await ouvrir();
let tours = 0;
for (; tours < 10; tours++) {
  adb("shell", "am", "start", "-a", "android.intent.action.VIEW", "-d", `${ID}:/rappel`);
  await page.waitForFunction(() => document.querySelector("main").innerText.includes("Vous venez de la notification."), null, { polling: 100, timeout: 15000 });
  adb("shell", "input", "keyevent", "KEYCODE_BACK");
  await page.waitForFunction(() => document.querySelector("main").innerText.includes("Vibrer"), null, { polling: 100, timeout: 15000 });
  console.log(`  aller-retour ${tours + 1}`);
}
dit("dix allers-retours", tours === 10, tours);
// Les mises à jour à distance, écrites par essais/miseajour.sh : le téléphone les prend sur cette machine.
if (process.argv[3]) {
  let version = "";
  const pris = [];
  const serveur = createServer((demande, reponse) => {
    pris.push(demande.url);
    readFile(join(process.argv[3], version, normalize(demande.url)), (absent, tout) => (reponse.writeHead(absent ? 404 : 200), reponse.end(tout)));
  }).listen(8099);
  adb("reverse", "tcp:8099", "tcp:8099");
  const lue = async (page) => (await page.innerText("#info")).match(/\d+\.\d+\.\d+$/)?.[0];
  const memoire = () => {
    try {
      return adb("shell", "run-as", ID, "cat", "shared_prefs/miseajour.xml");
    } catch {
      return "";
    }
  };
  // Une version se reçoit à une ouverture, et se montre à la suivante.
  const recevoir = async (nom, motif) => {
    version = nom;
    pris.length = 0;
    await ouvrir();
    for (let i = 0; i < 20 && !motif.test(memoire()); i++) await attendre(1000);
  };
  await recevoir("fausse", /"numero" value="3000"/);
  vu = [await lue(await ouvrir()), pris.includes("/miseajour.txt"), memoire()];
  dit("une version signée par un autre est refusée", vu[0] === "0.1.0" && vu[1] && !vu[2].includes('"3000"'), vu);
  await recevoir("bonne", /"numero" value="2000"/);
  vu = [await lue(await ouvrir()), pris.length];
  dit("une version de l'auteur se montre à l'ouverture suivante", vu[0] === "0.2.0", [vu, memoire()]);
  console.log(`  ${pris.length} demandes : ce qui n'a pas changé ne se retélécharge pas`);
  await recevoir("cassee", /"numero" value="4000"/);
  adb("shell", "am", "force-stop", ID);
  adb("shell", "am", "start", "-n", `${ID}/app.ryflow.hote.Application`);
  for (let i = 0; i < 45 && !/"refusee" value="4000"/.test(memoire()); i++) await attendre(1000);
  vu = [await lue(await ouvrir()), memoire()];
  dit("une version qui ne démarre pas rend sa place à la précédente", vu[0] === "0.2.0" && vu[1].includes('"refusee" value="4000"'), vu);
  serveur.close();
}
console.log(erreurs.length ? `${erreurs.length} échec(s)` : "Android : tout marche");
process.exit(erreurs.length ? 1 : 0);
