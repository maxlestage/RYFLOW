// Ajouté par RYFLOW dans une application iOS ou Android : le lien avec son hôte natif.
// L'hôte natif : une question, une réponse en JSON, `{ok}` ou `{error}`. `null` dans un navigateur.
const ryflowAttentes = new Map();
window.ryflowRepond = (numero, texte) => {
  const suite = ryflowAttentes.get(numero);
  ryflowAttentes.delete(numero);
  if (suite) suite(texte);
};
async function ryflowHote(quoi, contenu = {}) {
  const ios = window.webkit && webkit.messageHandlers && webkit.messageHandlers.ryflow, texte = JSON.stringify(contenu);
  if (!ios && !window.RyflowAndroid) return null;
  const rendu = JSON.parse(await (ios
    ? ios.postMessage({ quoi, contenu: texte })
    : new Promise((suite) => {
        const numero = Math.random().toString(36).slice(2);
        ryflowAttentes.set(numero, suite);
        RyflowAndroid.demande(numero, quoi, texte);
      })));
  if ("error" in rendu) throw Object.assign(new Error(rendu.error), { raison: rendu.error });
  return rendu.ok;
}

// Le serveur de l'application n'est pas sur l'appareil : son hôte le joint, à l'adresse de project.ryflow.
async function ryflowServeur(chemin, init = {}) {
  try {
    const { status, body } = await ryflowHote("serveur", { method: init.method || "GET", path: chemin, body: init.body || "" });
    return new Response(status === 204 ? null : body, { status, headers: { "content-type": "application/json" } });
  } catch {
    throw new TypeError("Failed to fetch");
  }
}

// Un interrupteur ou un choix se sent sous le doigt, comme ceux du système.
addEventListener("change", (e) => {
  if (e.isTrusted && e.target.matches("[role=switch],[type=radio]")) ryflowHote("haptic", { style: "light" }).catch(() => {});
}, true);
