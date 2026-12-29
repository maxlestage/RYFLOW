// Ajouté par RYFLOW : ce que l'appareil sait faire, demandé comme à un serveur.
// Dans l'application iOS ou Android, son hôte natif répond ; ailleurs, le navigateur.
async function ryflowAppareil(adresse, init) {
  const rend = (valeur, status = 200) => new Response(JSON.stringify(valeur), { status });
  const quoi = adresse.slice(7), contenu = init && init.body ? JSON.parse(init.body) : {};
  try {
    // Dans une application iOS ou Android, `pont.js` est là, et l'hôte natif répond le premier.
    const sait = typeof ryflowHote === "function" ? await ryflowHote("sait") : null;
    return rend(await (sait && sait.includes(quoi) ? ryflowHote(quoi, contenu) : ryflowSait[quoi](contenu)));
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
      const lu = new FileReader();
      await new Promise((suite) => ((lu.onload = suite), lu.readAsDataURL(new Blob(morceaux, { type }))));
      return ryflowPlace(lu.result);
    } finally {
      flux.getTracks().forEach((piste) => piste.stop());
    }
  },
  // Une photo prise ou choisie, réduite : elle ne quitte pas l'appareil.
  async photo() {
    const choix = document.createElement("input");
    choix.type = "file";
    choix.accept = "image/*";
    choix.hidden = true;
    document.body.append(choix);
    const fichier = await new Promise((suite) => {
      choix.onchange = () => suite(choix.files[0]);
      choix.oncancel = () => suite();
      choix.click();
    });
    choix.remove();
    if (!fichier) throw new DOMException("", "AbortError");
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
