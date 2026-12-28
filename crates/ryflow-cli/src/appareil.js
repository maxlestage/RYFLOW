
// Ajouté par RYFLOW : le menu Partager et la copie, demandés comme à un serveur.
async function ryflowAppareil(adresse, init) {
  const rend = (valeur, status = 200) => new Response(JSON.stringify(valeur), { status });
  try {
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
    return rend({ error: err.name === "AbortError" ? "cancelled" : "unavailable" }, 400);
  }
}
