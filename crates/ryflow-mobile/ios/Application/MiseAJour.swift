import CryptoKit
import Foundation

/// Une interface plus récente, reçue sans passer par le magasin : signée par l'auteur, vérifiée
/// fichier par fichier, montrée à l'ouverture suivante, et abandonnée si elle ne démarre pas.
@MainActor
enum MiseAJour {
    private struct Fichier: Decodable {
        let path: String
        let size: Int
        let sha256: String
    }

    private struct Contenu: Decodable {
        let id: String
        let host: String
        let number: Int
        let files: [Fichier]
    }

    private enum Refus: Error { case illisible, signature, fichier(String) }

    /// Celle rangée dans l'application.
    static let interne = Bundle.main.bundleURL.appending(path: "web").standardizedFileURL
    private static var cherchee = false

    /// Ce fichier est-il dans ce dossier ? Morceau par morceau : le système met une barre à la fin
    /// d'un dossier qui existe, et pas à celle d'un dossier qui n'existe pas encore.
    static func contient(_ dossier: URL, _ fichier: URL) -> Bool {
        let morceaux = { (lieu: URL) in lieu.standardizedFileURL.pathComponents.filter { $0 != "/" } }
        let la = morceaux(dossier), ici = morceaux(fichier)
        return ici.count > la.count && ici.starts(with: la)
    }

    private static func reglage(_ nom: String) -> String { Bundle.main.object(forInfoDictionaryKey: nom) as? String ?? "" }
    private static var adresse: String { reglage("RyflowUpdates") }
    /// Ce que cet hôte sait faire : une interface faite pour un autre attend le magasin.
    private static var hote: String { reglage("RyflowHost") }
    private static var propre: Int { Int(reglage("CFBundleVersion")) ?? 0 }
    private static var memoire: UserDefaults { .standard }
    private static var rangement: URL { URL.applicationSupportDirectory.appending(path: "miseajour").standardizedFileURL }

    /// Le dossier de l'interface à montrer. Deux ouvertures sans démarrer : cette version ne marche pas ici.
    static func dossier() -> URL { memoire.integer(forKey: "maj_essais") >= 2 ? abandonner() : choisir() }

    /// La version reçue, si elle est faite pour cet hôte et plus récente que lui ; sinon celle de l'application.
    private static func choisir() -> URL {
        let numero = memoire.integer(forKey: "maj_numero")
        let la = rangement.appending(path: "\(numero)").standardizedFileURL
        guard !adresse.isEmpty, numero > propre, memoire.string(forKey: "maj_hote") == hote,
              FileManager.default.fileExists(atPath: la.appending(path: "index.html").path(percentEncoded: false))
        else { return interne }
        memoire.set(memoire.integer(forKey: "maj_essais") + 1, forKey: "maj_essais")
        return la
    }

    /// L'interface montrée a démarré.
    static func vivante() { memoire.set(0, forKey: "maj_essais") }

    /// L'interface reçue ne démarre pas : plus jamais elle, et retour à la précédente.
    static func abandonner() -> URL {
        memoire.set(max(memoire.integer(forKey: "maj_numero"), memoire.integer(forKey: "maj_refusee")), forKey: "maj_refusee")
        memoire.set(memoire.integer(forKey: "maj_avant"), forKey: "maj_numero")
        memoire.removeObject(forKey: "maj_avant")
        memoire.set(0, forKey: "maj_essais")
        return choisir()
    }

    /// Cherche une version plus récente, une fois par ouverture. `avant` est celle que l'on montre.
    static func chercher(avant: URL) async {
        guard !adresse.isEmpty, !cherchee else { return }
        cherchee = true
        do {
            try await recevoir(avant: avant)
        } catch {
            // Pas de réseau, ou une version qui n'est pas de l'auteur : l'application reste comme elle est.
            print("RYFLOW mise à jour : \(error)")
        }
    }

    private static func recevoir(avant: URL) async throws {
        let recu = try await lire("miseajour.txt")
        guard let fin = recu.firstIndex(of: 10), let ligne = String(data: recu[..<fin], encoding: .utf8),
              let signature = octets(ligne), let cle = octets(reglage("RyflowUpdatesKey"))
        else { throw Refus.illisible }
        let texte = Data(recu[(fin + 1)...])
        guard try P256.Signing.PublicKey(derRepresentation: cle).isValidSignature(.init(derRepresentation: signature), for: texte)
        else { throw Refus.signature }
        let contenu = try JSONDecoder().decode(Contenu.self, from: texte)
        let connue = max(propre, memoire.integer(forKey: "maj_numero"), memoire.integer(forKey: "maj_refusee"))
        guard contenu.id == Bundle.main.bundleIdentifier, contenu.host == hote, contenu.number > connue else { return }
        let fichiers = FileManager.default
        let neuf = rangement.appending(path: "en-cours").standardizedFileURL
        try? fichiers.removeItem(at: neuf)
        var total = 0
        for fichier in contenu.files {
            let la = neuf.appending(path: fichier.path).standardizedFileURL
            total += max(fichier.size, 0)
            guard fichier.size >= 0, total < 200 << 20, contient(neuf, la),
                  fichier.sha256.wholeMatch(of: /[0-9a-f]{64}/) != nil
            else { throw Refus.fichier(fichier.path) }
            // Ce qui n'a pas changé ne se télécharge pas.
            var octets = (try? Data(contentsOf: avant.appending(path: fichier.path))) ?? Data()
            if empreinte(octets) != fichier.sha256 { octets = try await lire("f/" + fichier.sha256) }
            guard empreinte(octets) == fichier.sha256 else { throw Refus.fichier(fichier.path) }
            try fichiers.createDirectory(at: la.deletingLastPathComponent(), withIntermediateDirectories: true)
            try octets.write(to: la)
        }
        guard fichiers.fileExists(atPath: neuf.appending(path: "index.html").path(percentEncoded: false)) else { throw Refus.illisible }
        // Elle se retéléchargerait : pas la peine de la copier dans iCloud.
        var sansCopie = URLResourceValues(), ici = rangement
        sansCopie.isExcludedFromBackup = true
        try ici.setResourceValues(sansCopie)
        let prete = rangement.appending(path: "\(contenu.number)").standardizedFileURL
        try? fichiers.removeItem(at: prete)
        try fichiers.moveItem(at: neuf, to: prete)
        memoire.set(avant == interne ? 0 : memoire.integer(forKey: "maj_numero"), forKey: "maj_avant")
        memoire.set(contenu.number, forKey: "maj_numero")
        memoire.set(hote, forKey: "maj_hote")
        memoire.set(0, forKey: "maj_essais")
        for autre in (try? fichiers.contentsOfDirectory(at: rangement, includingPropertiesForKeys: nil)) ?? []
        where ![prete.lastPathComponent, avant.lastPathComponent].contains(autre.lastPathComponent) {
            try? fichiers.removeItem(at: autre)
        }
    }

    private static func lire(_ nom: String) async throws -> Data {
        guard let lien = URL(string: adresse + nom) else { throw Refus.illisible }
        let demande = URLRequest(url: lien, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 30)
        let (recu, reponse) = try await URLSession.shared.data(for: demande)
        guard (reponse as? HTTPURLResponse)?.statusCode == 200 else { throw Refus.fichier(nom) }
        return recu
    }

    private static func empreinte(_ octets: Data) -> String {
        SHA256.hash(data: octets).map { String(format: "%02x", $0) }.joined()
    }

    private static func octets(_ chiffres: String) -> Data? {
        let lettres = Array(chiffres.utf8)
        guard !lettres.isEmpty, lettres.count.isMultiple(of: 2) else { return nil }
        let lus = stride(from: 0, to: lettres.count, by: 2).map { UInt8(String(decoding: lettres[$0...($0 + 1)], as: UTF8.self), radix: 16) }
        return lus.contains(nil) ? nil : Data(lus.compactMap { $0 })
    }
}
