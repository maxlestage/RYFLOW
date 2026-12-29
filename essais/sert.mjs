// Sert un dossier sur un port libre, comme un hébergement de fichiers.
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";

const GENRES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".wasm": "application/wasm", ".json": "application/json", ".png": "image/png", ".webp": "image/webp", ".mp4": "video/mp4", ".mp3": "audio/mpeg", ".webmanifest": "application/manifest+json" };

export function servir(dossier) {
  const serveur = createServer(async (demande, reponse) => {
    const chemin = decodeURIComponent(demande.url.split("?")[0]).replace(/\/$/, "/index.html");
    try {
      const contenu = await readFile(join(dossier, normalize(chemin)));
      reponse.writeHead(200, { "content-type": GENRES[extname(chemin)] ?? "text/plain; charset=utf-8" }).end(contenu);
    } catch {
      reponse.writeHead(404).end();
    }
  });
  return new Promise((pret) => serveur.listen(0, "127.0.0.1", () => pret({ adresse: `http://127.0.0.1:${serveur.address().port}/`, fermer: () => serveur.close() })));
}
