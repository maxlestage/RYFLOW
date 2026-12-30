// Ajouté par RYFLOW : le moteur se compile pendant qu'il arrive. Quand une page en a plusieurs,
// comme le Studio et son aperçu, WebKit oublie parfois de rendre celui qu'il a compilé :
// l'écran se voit, et rien ne répond. Une seconde et demie après son arrivée, on le compile
// donc sur place, sans rien attendre de lui ; le premier des deux qui est prêt sert.
async function ryflowMoteur(imports) {
  const vite = WebAssembly.instantiateStreaming(fetch(WASM_URL), imports);
  const adresse = new URL(WASM_URL, location.href).href;
  let fini = false;
  const noter = () => (fini = true);
  vite.then(noter, noter);
  const secours = async () => {
    for (let tours = 0, la = 0; la < 3 && tours < 40; tours++) {
      await new Promise((suite) => setTimeout(suite, 500));
      if (fini) return vite;
      if (performance.getEntriesByName(adresse).length) la++;
    }
    const octets = await (await fetch(WASM_URL)).arrayBuffer();
    if (fini) return vite;
    try {
      const module = new WebAssembly.Module(octets);
      return { module, instance: new WebAssembly.Instance(module, imports) };
    } catch {
      // Un autre navigateur refuse de compiler sur place un si grand fichier, et n'en a pas besoin.
      return vite;
    }
  };
  return Promise.race([vite, secours()]);
}
