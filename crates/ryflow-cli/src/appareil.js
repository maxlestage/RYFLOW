// Ajouté par RYFLOW : ce que l'appareil sait faire, demandé comme à un serveur.
// Dans l'application iOS ou Android, son hôte natif répond ; ailleurs, le navigateur.
async function ryflowAppareil(adresse, init) {
  const rend = (valeur, status = 200) => new Response(JSON.stringify(valeur), { status });
  const quoi = adresse.slice(7), contenu = init && init.body ? JSON.parse(init.body) : {};
  try {
    // Dans une application iOS ou Android, `pont.js` est là, et l'hôte natif répond le premier.
    const sait = typeof ryflowHote === "function" ? await ryflowHote("sait") : null;
    const dit = await (sait && sait.includes(quoi) ? ryflowHote(quoi, contenu) : ryflowSait[quoi](contenu));
    // Mise à jour à distance, l'interface est plus récente que son hôte : c'est sa version que l'on voit.
    return rend(quoi === "info" ? { ...dit, version: RYFLOW.version } : dit);
  } catch (err) {
    const raisons = { AbortError: "cancelled", QuotaExceededError: "full", NotAllowedError: "refused", TimeoutError: "timeout" };
    return rend({ error: err.raison || raisons[err.name] || "unavailable" }, 400);
  }
}

const ryflowSait = {
  async copy({ text }) {
    await navigator.clipboard.writeText(text);
    return true;
  },
  async share({ title, text, url }) {
    const quoi = {};
    if (title) quoi.title = title;
    if (text) quoi.text = text;
    if (url) quoi.url = new URL(url, location.href).href;
    try {
      await navigator.share(quoi);
    } catch (err) {
      // Un navigateur dit la même chose d'un refus et d'un appareil sans ce menu.
      throw err.name === "NotAllowedError" ? new Error() : err;
    }
    return true;
  },
  haptic({ style }) {
    const durees = { light: 10, medium: 20, heavy: 35, success: [12, 60, 24], warning: [24, 80, 24], error: [30, 50, 30, 50, 30] };
    if (!navigator.vibrate || !navigator.vibrate(durees[style])) throw new Error();
    return true;
  },
  // La position, une fois.
  locate() {
    if (!navigator.geolocation) throw new Error();
    const chercher = (reglage) => new Promise((oui, non) =>
      navigator.geolocation.getCurrentPosition(
        ({ coords: c }) => oui({ latitude: c.latitude, longitude: c.longitude, accuracy: c.accuracy }),
        ({ code }) => non(Object.assign(new Error(), { raison: ["unavailable", "refused", "unavailable", "timeout"][code] })),
        { maximumAge: 60000, ...reglage },
      ));
    // Le réseau d'abord, rapide et sobre ; sans lui, le GPS.
    return chercher({ timeout: 8000 }).catch((e) => {
      if (e.raison === "refused") throw e;
      return chercher({ timeout: 20000, enableHighAccuracy: true });
    });
  },
  // Un navigateur ne sait pas prévenir une fois la page fermée : l'attente dure tant qu'elle est ouverte.
  async notify({ id, title, text, to, after }) {
    if (!window.Notification) throw new Error();
    const droit = Notification.permission === "default" ? await Notification.requestPermission() : Notification.permission;
    if (droit !== "granted") throw Object.assign(new Error(), { raison: "refused" });
    clearTimeout(ryflowRappels.get(id));
    const montrer = async () => {
      const reglage = { body: text, tag: id, data: to };
      const garde = navigator.serviceWorker && (await navigator.serviceWorker.getRegistration());
      if (garde) return garde.showNotification(title, reglage);
      new Notification(title, reglage).onclick = () => (window.focus(), to && (location.hash = to.slice(1)));
    };
    if (after) ryflowRappels.set(id, setTimeout(montrer, after * 1000));
    else await montrer();
    return true;
  },
  async forget({ id }) {
    clearTimeout(ryflowRappels.get(id));
    const garde = navigator.serviceWorker && (await navigator.serviceWorker.getRegistration());
    if (garde) for (const n of await garde.getNotifications({ tag: id })) n.close();
    return true;
  },
  // Ce qui est là : "yes", "ask" si la personne n'a pas encore répondu, "no" sinon.
  async can() {
    const droit = async (nom, la) => {
      if (!la) return "no";
      try {
        return { granted: "yes", prompt: "ask", denied: "no" }[(await navigator.permissions.query({ name: nom })).state];
      } catch {
        return "ask";
      }
    };
    const la = (x) => (x ? "yes" : "no");
    return {
      share: la(navigator.share), copy: la(navigator.clipboard), photo: "yes", haptic: la(navigator.vibrate && navigator.maxTouchPoints),
      locate: await droit("geolocation", navigator.geolocation),
      notify: { granted: "yes", default: "ask" }[window.Notification && Notification.permission] || "no",
      record: await droit("microphone", navigator.mediaDevices && window.MediaRecorder),
      unlock: "no", contact: la(navigator.contacts && navigator.contacts.select),
      online: la(navigator.onLine),
    };
  },
  // Répond quand la personne revient à l'application, après l'avoir quittée. L'hôte Android le
  // dit lui-même (`ryflow-reprise`) ; ailleurs, c'est la page qui se montre de nouveau.
  resumed: () =>
    new Promise((suite) => {
      let partie = document.hidden;
      const revenir = () => {
        document.removeEventListener("visibilitychange", voir);
        removeEventListener("ryflow-reprise", revenir);
        suite(true);
      };
      const voir = () => {
        if (document.hidden) partie = true;
        else if (partie) revenir();
      };
      document.addEventListener("visibilitychange", voir);
      addEventListener("ryflow-reprise", revenir);
    }),
  // Un son du microphone, qui reste sur l'appareil.
  async record({ seconds }) {
    const flux = await navigator.mediaDevices.getUserMedia({ audio: true });
    try {
      const type = ["audio/mp4", "audio/webm"].find((t) => MediaRecorder.isTypeSupported(t));
      const prise = new MediaRecorder(flux, { mimeType: type, audioBitsPerSecond: 32000 }), morceaux = [];
      prise.ondataavailable = (e) => morceaux.push(e.data);
      const fin = new Promise((suite) => (prise.onstop = suite));
      prise.start();
      setTimeout(() => prise.state !== "inactive" && prise.stop(), seconds * 1000);
      await fin;
      return ryflowPlace(await ryflowDonnee(new Blob(morceaux, { type })));
    } finally {
      flux.getTracks().forEach((piste) => piste.stop());
    }
  },
  open({ url }) {
    const lien = Object.assign(document.createElement("a"), { href: url, target: url.startsWith("https:") ? "_blank" : "", rel: "noopener" });
    lien.click();
    return true;
  },
  // Un secret, chiffré par une clé que même la page ne peut pas lire. L'hôte natif a mieux : un trousseau.
  async hide({ name, text }) {
    const iv = crypto.getRandomValues(new Uint8Array(12));
    const boite = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, await ryflowCle(), new TextEncoder().encode(text));
    await ryflowBase.dans(".coffre", "readwrite", (t) => t.put({ iv, boite }, name));
    return true;
  },
  async reveal({ name }) {
    const garde = await ryflowBase.dans(".coffre", "readonly", (t) => t.get(name));
    if (!garde) throw Object.assign(new Error(), { raison: "missing" });
    return new TextDecoder().decode(await crypto.subtle.decrypt({ name: "AES-GCM", iv: garde.iv }, await ryflowCle(), garde.boite));
  },
  async erase({ name }) {
    await ryflowBase.dans(".coffre", "readwrite", (t) => t.delete(name));
    return true;
  },
  async file({ types }) {
    const fichier = await ryflowChoisir(types.join(","));
    if (fichier.size > 5e6) throw Object.assign(new Error(), { raison: "full" });
    const octets = new Uint8Array(await fichier.arrayBuffer());
    let text = "", data = "";
    try {
      if (octets.includes(0)) throw 0;
      text = new TextDecoder("utf-8", { fatal: true }).decode(octets);
    } catch {
      data = await ryflowDonnee(fichier);
    }
    return { name: fichier.name, size: fichier.size, text, data };
  },
  async save({ name, content }) {
    const [, type, base] = /^data:([\w/+.-]+)[^,]*;base64,(.*)$/s.exec(content) || [];
    const octets = base === undefined ? content : Uint8Array.from(atob(base), (c) => c.charCodeAt(0));
    const fichier = new File([octets], name, { type: type || (/\.csv$/i.test(name) ? "text/csv" : /\.json$/i.test(name) ? "application/json" : "text/plain") });
    // Sur un téléphone, le menu Partager sait ranger un fichier ; ailleurs, il se télécharge.
    if (matchMedia("(hover: none)").matches && navigator.canShare && navigator.canShare({ files: [fichier] })) await navigator.share({ files: [fichier] });
    else {
      const lien = Object.assign(document.createElement("a"), { href: URL.createObjectURL(fichier), download: name });
      lien.click();
      setTimeout(() => URL.revokeObjectURL(lien.href), 10000);
    }
    return true;
  },
  async contact() {
    if (!navigator.contacts || !navigator.contacts.select) throw new Error();
    const [qui] = await navigator.contacts.select(["name", "tel", "email"], { multiple: false });
    if (!qui) throw new DOMException("", "AbortError");
    const premier = (l) => (l && l[0]) || "";
    return { name: premier(qui.name), phone: premier(qui.tel), email: premier(qui.email) };
  },
  paste: () => navigator.clipboard.readText(),
  async awake({ on }) {
    ryflowEveil.voulu = on;
    await ryflowEveil.tenir();
    return true;
  },
  async badge({ count }) {
    if (navigator.setAppBadge) await (count ? navigator.setAppBadge(count) : navigator.clearAppBadge());
    return true;
  },
  info: () => ({ platform: "web", system: "", model: "", version: RYFLOW.version, language: navigator.language }),
  base: (quoi) => ryflowBase[quoi.do](quoi),
  // Une photo prise ou choisie, réduite : elle ne quitte pas l'appareil.
  async photo() {
    const fichier = await ryflowChoisir("image/*");
    const image = await createImageBitmap(fichier);
    const taille = Math.min(1, 1000 / Math.max(image.width, image.height));
    const toile = document.createElement("canvas");
    toile.width = Math.max(1, Math.round(image.width * taille));
    toile.height = Math.max(1, Math.round(image.height * taille));
    const dessin = toile.getContext("2d");
    dessin.fillStyle = "#fff";
    dessin.fillRect(0, 0, toile.width, toile.height);
    dessin.drawImage(image, 0, 0, toile.width, toile.height);
    image.close();
    return ryflowPlace(toile.toDataURL("image/jpeg", 0.75));
  },
};
const ryflowRappels = new Map();

// Un fichier que la personne choisit ; y renoncer est une réponse.
async function ryflowChoisir(accept) {
  const choix = Object.assign(document.createElement("input"), { type: "file", accept, hidden: true });
  document.body.append(choix);
  const fichier = await new Promise((suite) => {
    choix.onchange = () => suite(choix.files[0]);
    choix.oncancel = () => suite();
    choix.click();
  });
  choix.remove();
  if (!fichier) throw new DOMException("", "AbortError");
  return fichier;
}
const ryflowDonnee = (objet) => new Promise((suite, non) => {
  const lu = new FileReader();
  lu.onload = () => suite(lu.result);
  lu.onerror = () => non(lu.error);
  lu.readAsDataURL(objet);
});

// L'écran reste allumé tant que l'application est devant ; le système l'oublie quand on part.
const ryflowEveil = {
  voulu: false, verrou: null,
  async tenir() {
    if (!this.voulu) return void (this.verrou && (await this.verrou.release(), (this.verrou = null)));
    if (navigator.wakeLock && !document.hidden) this.verrou = await navigator.wakeLock.request("screen").catch(() => null);
  },
};
document.addEventListener("visibilitychange", () => ryflowEveil.voulu && ryflowEveil.tenir());

// La base : une table, un magasin d'IndexedDB. Tout ce que demande `all` se fait ici, ligne à ligne :
// une longue table n'est jamais en mémoire en entier, sauf pour la ranger par un champ.
const ryflowBase = {
  attente: Promise.resolve(),
  ouvrir: (version, preparer) => new Promise((oui, non) => {
    const o = indexedDB.open("ryflow:" + RYFLOW.id, version);
    o.onupgradeneeded = () => preparer && preparer(o.result);
    o.onsuccess = () => ((o.result.onversionchange = () => o.result.close()), oui(o.result));
    o.onerror = () => non(o.error);
  }),
  // Une table neuve se crée la première fois que l'on y écrit ; les demandes passent l'une après l'autre.
  dans(table, mode, faire) {
    const suite = this.attente.then(async () => {
      let base = await this.ouvrir();
      if (!base.objectStoreNames.contains(table)) {
        const neuve = base.version + 1;
        base.close();
        base = await this.ouvrir(neuve, (b) => b.createObjectStore(table));
      }
      try {
        return await new Promise((oui, non) => {
          const t = base.transaction(table, mode), rendu = faire(t.objectStore(table));
          t.oncomplete = () => oui(rendu && "result" in rendu ? rendu.result : rendu);
          t.onabort = t.onerror = () => non(t.error || new DOMException("", "QuotaExceededError"));
        });
      } finally {
        base.close();
      }
    });
    this.attente = suite.catch(() => {});
    return suite;
  },
  put({ table, rows }) {
    return this.dans(table, "readwrite", (t) => void rows.forEach((l) => t.put(l.value, l.id))).then(() => true);
  },
  async get({ table, id }) {
    const [value, la] = await this.dans(table, "readonly", (t) => {
      const lu = t.get(id), nombre = t.count(id);
      return { get result() { return [lu.result, nombre.result]; } };
    });
    if (!la) throw Object.assign(new Error(), { raison: "missing" });
    return { id, value };
  },
  count: ({ table }) => ryflowBase.dans(table, "readonly", (t) => t.count()),
  remove: ({ table, id }) => ryflowBase.dans(table, "readwrite", (t) => void t.delete(id)).then(() => true),
  clear: ({ table }) => ryflowBase.dans(table, "readwrite", (t) => void t.clear()).then(() => true),
  async all({ table, by, down, from, to, find, skip, limit }) {
    const simple = (x) => String(x).normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
    const cherche = simple(find || ""), au_plus = Math.min(limit, 1000);
    const contient = (v) => (v && typeof v === "object" ? Object.values(v).some(contient) : simple(v ?? "").includes(cherche));
    const champ = (v) => (v && typeof v === "object" ? v[by] : undefined);
    const garde = (v) => (!cherche || contient(v)) && (!by || ((from === undefined || champ(v) >= from) && (to === undefined || champ(v) <= to)));
    const lignes = [];
    let passees = 0;
    await this.dans(table, "readonly", (t) => {
      t.openCursor(null, down && !by ? "prev" : "next").onsuccess = ({ target: { result: c } }) => {
        if (!c) return;
        if (garde(c.value) && (by || passees++ >= skip)) lignes.push({ id: c.key, value: c.value });
        if (by || lignes.length < au_plus) c.continue();
      };
    });
    if (!by) return lignes;
    const compare = (a, b) => (typeof a === "number" && typeof b === "number" ? a - b : String(a ?? "").localeCompare(String(b ?? ""), undefined, { numeric: true, sensitivity: "base" }));
    lignes.sort((a, b) => (down ? -1 : 1) * compare(champ(a.value), champ(b.value)));
    return lignes.slice(skip, skip + au_plus);
  },
};
let ryflowSerrure = null;
const ryflowCle = () => (ryflowSerrure ||= (async () => {
  const lue = await ryflowBase.dans(".serrure", "readonly", (t) => t.get("cle"));
  if (lue) return lue;
  const neuve = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
  await ryflowBase.dans(".serrure", "readwrite", (t) => t.put(neuve, "cle"));
  return neuve;
})());

// Reste-t-il la place de le garder ? Sinon, on perdrait en silence ce qui suit.
function ryflowPlace(contenu) {
  try {
    localStorage.setItem("ryflow essai", contenu);
  } catch (err) {
    if (err.name === "QuotaExceededError") throw err;
  } finally {
    try { localStorage.removeItem("ryflow essai"); } catch {}
  }
  return contenu;
}
