
// Ajouté par RYFLOW : le menu Partager, la copie et la photo, demandés comme à un serveur.
async function ryflowAppareil(adresse, init) {
  const rend = (valeur, status = 200) => new Response(JSON.stringify(valeur), { status });
  try {
    if (adresse === "ryflow:photo") return rend(await ryflowPhoto());
    const { title, text, url } = JSON.parse(init.body);
    if (adresse === "ryflow:copy") {
      await navigator.clipboard.writeText(text);
    } else {
      const quoi = {};
      if (title) quoi.title = title;
      if (text) quoi.text = text;
      if (url) quoi.url = new URL(url, location.href).href;
      await navigator.share(quoi);
    }
    return rend(true);
  } catch (err) {
    return rend({ error: { AbortError: "cancelled", QuotaExceededError: "full" }[err.name] || "unavailable" }, 400);
  }
}
// Une photo prise ou choisie, réduite : elle ne quitte pas l'appareil.
async function ryflowPhoto() {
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
  const photo = toile.toDataURL("image/jpeg", 0.75);
  // Reste-t-il la place de la garder ? Sinon, on perdrait en silence ce qui suit.
  try {
    localStorage.setItem("ryflow essai", photo);
  } catch (err) {
    if (err.name === "QuotaExceededError") throw err;
  } finally {
    try { localStorage.removeItem("ryflow essai"); } catch {}
  }
  return photo;
}
