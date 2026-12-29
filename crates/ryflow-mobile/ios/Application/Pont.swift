import AVFoundation
import ContactsUI
import CoreLocation
import LocalAuthentication
import Network
import Security
import UIKit
import UserNotifications
import WebKit

/// Pourquoi l'appareil n'a pas fait ce qui était demandé : le mot que reçoit l'application.
struct Refus: Error {
    let raison: String
    static let refuse = Refus(raison: "refused")
    static let annule = Refus(raison: "cancelled")
    static let absent = Refus(raison: "unavailable")
    static let vide = Refus(raison: "missing")
}

/// Répond à ce que l'interface demande à l'appareil.
final class Pont: NSObject, WKScriptMessageHandlerWithReply {
    weak var page: Page?
    private let lieu = Lieu()
    private let micro = Micro()
    private let carnet = Carnet()
    private let reseau = NWPathMonitor()
    private static let permis = Bundle.main.object(forInfoDictionaryKey: "RyflowPermissions") as? [String] ?? []

    override init() {
        super.init()
        reseau.start(queue: .main)
    }

    func userContentController(_ controle: WKUserContentController, didReceive message: WKScriptMessage) async -> (Any?, String?) {
        // La seule page de l'application, jamais une autre origine.
        guard message.frameInfo.isMainFrame, message.frameInfo.securityOrigin.protocol == "ryflow",
              let demande = message.body as? [String: Any], let quoi = demande["quoi"] as? String,
              let texte = demande["contenu"] as? String,
              let contenu = try? JSONSerialization.jsonObject(with: Data(texte.utf8)) as? [String: Any]
        else { return (nil, "demande illisible") }
        let rendu: [String: Any]
        do {
            rendu = ["ok": try await traiter(quoi, contenu)]
        } catch {
            rendu = ["error": (error as? Refus)?.raison ?? "unavailable"]
        }
        let json = (try? JSONSerialization.data(withJSONObject: rendu)).map { String(decoding: $0, as: UTF8.self) }
        return (json, json == nil ? "réponse illisible" : nil)
    }

    private func traiter(_ quoi: String, _ contenu: [String: Any]) async throws -> Any {
        let mot = { (nom: String) in contenu[nom] as? String ?? "" }
        switch quoi {
        case "sait": return ["share", "copy", "haptic", "notify", "forget", "locate", "record", "can", "open", "unlock", "hide", "reveal", "erase", "save", "contact", "paste", "awake", "badge", "info"]
        case "copy": UIPasteboard.general.string = mot("text")
        case "haptic": vibrer(mot("style"))
        case "share": try await partager(mot("title"), mot("text"), mot("url"))
        case "notify": try await prevenir(contenu)
        case "forget":
            UNUserNotificationCenter.current().removePendingNotificationRequests(withIdentifiers: [mot("id")])
            UNUserNotificationCenter.current().removeDeliveredNotifications(withIdentifiers: [mot("id")])
        case "locate":
            guard Self.permis.contains("location") else { throw Refus.refuse }
            let ici = try await lieu.trouver()
            return ["latitude": ici.coordinate.latitude, "longitude": ici.coordinate.longitude, "accuracy": max(0, ici.horizontalAccuracy)]
        case "record":
            guard Self.permis.contains("microphone") else { throw Refus.refuse }
            return try await micro.enregistrer(secondes: contenu["seconds"] as? Double ?? 5)
        case "can": return await capacites()
        case "open":
            guard let adresse = URL(string: mot("url")), ["https", "tel", "sms", "mailto"].contains(adresse.scheme),
                  await UIApplication.shared.open(adresse)
            else { throw Refus.absent }
        case "unlock": try await deverrouiller(mot("reason"))
        case "hide": try Coffre.ranger(mot("name"), mot("text"))
        case "reveal": return try Coffre.lire(mot("name"))
        case "erase": Coffre.jeter(mot("name"))
        case "save": try await donner(mot("name"), mot("content"))
        case "contact":
            guard let page else { throw Refus.absent }
            return try await carnet.choisir(sur: page)
        case "paste": return UIPasteboard.general.string ?? ""
        case "awake": UIApplication.shared.isIdleTimerDisabled = contenu["on"] as? Bool ?? false
        case "badge": try? await UNUserNotificationCenter.current().setBadgeCount((contenu["count"] as? NSNumber)?.intValue ?? 0)
        case "info":
            return [
                "platform": "ios", "system": UIDevice.current.systemName + " " + UIDevice.current.systemVersion, "model": UIDevice.current.model,
                "version": Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "",
                "language": Locale.preferredLanguages.first ?? "",
            ]
        case "serveur": return try await interroger(mot("method"), mot("path"), mot("body"))
        default: throw Refus.absent
        }
        return true
    }

    /// Une demande au serveur de l'application, à l'adresse de project.ryflow.
    private func interroger(_ methode: String, _ chemin: String, _ corps: String) async throws -> [String: Any] {
        guard let site = Bundle.main.object(forInfoDictionaryKey: "RyflowSite") as? String, !site.isEmpty,
              chemin.hasPrefix("/"), !chemin.hasPrefix("//"), let adresse = URL(string: site + chemin.dropFirst())
        else { throw Refus(raison: "network") }
        var demande = URLRequest(url: adresse, timeoutInterval: 20)
        demande.httpMethod = methode.uppercased()
        demande.setValue("application/json", forHTTPHeaderField: "Accept")
        if !corps.isEmpty {
            demande.setValue("application/json", forHTTPHeaderField: "Content-Type")
            demande.httpBody = Data(corps.utf8)
        }
        guard let (contenu, reponse) = try? await URLSession.shared.data(for: demande), let reponse = reponse as? HTTPURLResponse
        else { throw Refus(raison: "network") }
        return ["status": reponse.statusCode, "body": String(decoding: contenu, as: UTF8.self)]
    }

    private func vibrer(_ genre: String) {
        switch genre {
        case "success": UINotificationFeedbackGenerator().notificationOccurred(.success)
        case "warning": UINotificationFeedbackGenerator().notificationOccurred(.warning)
        case "error": UINotificationFeedbackGenerator().notificationOccurred(.error)
        case "heavy": UIImpactFeedbackGenerator(style: .heavy).impactOccurred()
        case "medium": UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        default: UIImpactFeedbackGenerator(style: .light).impactOccurred()
        }
    }

    private func partager(_ titre: String, _ texte: String, _ adresse: String) async throws {
        guard let page else { throw Refus.absent }
        let site = Bundle.main.object(forInfoDictionaryKey: "RyflowSite") as? String ?? ""
        var tout: [Any] = texte.isEmpty ? [] : [texte]
        // L'adresse d'un écran n'a de sens pour d'autres que si l'application est aussi sur le Web.
        let entiere = adresse.hasPrefix("https://") ? adresse : site.isEmpty || adresse.isEmpty ? "" : site + adresse
        if let lien = URL(string: entiere) { tout.append(lien) }
        try await montrer(tout, titre, sur: page)
    }

    /// Le menu Partager du système, et si la personne en a fait quelque chose.
    private func montrer(_ tout: [Any], _ titre: String, sur page: Page) async throws {
        let menu = UIActivityViewController(activityItems: tout, applicationActivities: nil)
        if !titre.isEmpty { menu.title = titre }
        menu.popoverPresentationController?.sourceView = page.view
        menu.popoverPresentationController?.sourceRect = CGRect(x: page.view.bounds.midX, y: page.view.bounds.midY, width: 1, height: 1)
        let fait = await withCheckedContinuation { suite in
            menu.completionWithItemsHandler = { _, fait, _, _ in suite.resume(returning: fait) }
            page.present(menu, animated: true)
        }
        if !fait { throw Refus.annule }
    }

    /// Un fichier, que la personne range ou envoie avec le menu Partager.
    private func donner(_ nom: String, _ contenu: String) async throws {
        guard let page, !nom.isEmpty, !nom.contains("/"), !nom.hasPrefix(".") else { throw Refus.absent }
        var octets = Data(contenu.utf8)
        if contenu.hasPrefix("data:"), let debut = contenu.range(of: ";base64,") {
            guard let lus = Data(base64Encoded: String(contenu[debut.upperBound...])) else { throw Refus.absent }
            octets = lus
        }
        let dossier = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: dossier, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dossier) }
        let fichier = dossier.appending(path: nom)
        try octets.write(to: fichier, options: .completeFileProtection)
        try await montrer([fichier], "", sur: page)
    }

    /// Le visage, le doigt ou le code : le système demande, l'application n'apprend que la réponse.
    private func deverrouiller(_ pourquoi: String) async throws {
        guard Self.permis.contains("biometrics") else { throw Refus.refuse }
        let garde = LAContext()
        guard garde.canEvaluatePolicy(.deviceOwnerAuthentication, error: nil) else { throw Refus.absent }
        do {
            guard try await garde.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: pourquoi) else { throw Refus.annule }
        } catch {
            throw Refus.annule
        }
    }

    private func prevenir(_ quoi: [String: Any]) async throws {
        guard Self.permis.contains("notifications"),
              try await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge])
        else { throw Refus.refuse }
        let avis = UNMutableNotificationContent()
        avis.title = quoi["title"] as? String ?? ""
        avis.body = quoi["text"] as? String ?? ""
        avis.userInfo = ["to": quoi["to"] as? String ?? ""]
        avis.sound = .default
        let attente = quoi["after"] as? Double ?? 0
        let quand = attente > 0 ? UNTimeIntervalNotificationTrigger(timeInterval: attente, repeats: false) : nil
        try await UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: quoi["id"] as? String ?? "ryflow", content: avis, trigger: quand))
    }

    /// « yes », « ask » si la personne n'a pas encore répondu, « no » sinon.
    private func capacites() async -> [String: String] {
        let avis = await UNUserNotificationCenter.current().notificationSettings().authorizationStatus
        let micro = AVAudioApplication.shared.recordPermission
        return [
            "share": "yes", "copy": "yes", "photo": "yes",
            "haptic": UIDevice.current.userInterfaceIdiom == .phone ? "yes" : "no",
            "locate": !Self.permis.contains("location") ? "no" : lieu.droit,
            "notify": !Self.permis.contains("notifications") || avis == .denied ? "no" : avis == .notDetermined ? "ask" : "yes",
            "record": !Self.permis.contains("microphone") || micro == .denied ? "no" : micro == .undetermined ? "ask" : "yes",
            "unlock": Self.permis.contains("biometrics") && LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: nil) ? "yes" : "no",
            "contact": "yes",
            "online": reseau.currentPath.status == .satisfied ? "yes" : "no",
        ]
    }
}

/// La position, une fois.
@MainActor
final class Lieu: NSObject, @preconcurrency CLLocationManagerDelegate {
    private let gps = CLLocationManager()
    private var attentes: [CheckedContinuation<CLLocation, any Error>] = []

    override init() {
        super.init()
        gps.delegate = self
        gps.desiredAccuracy = kCLLocationAccuracyNearestTenMeters
    }

    var droit: String {
        switch gps.authorizationStatus {
        case .notDetermined: "ask"
        case .denied, .restricted: "no"
        default: "yes"
        }
    }

    func trouver() async throws -> CLLocation {
        try await withCheckedThrowingContinuation { suite in
            attentes.append(suite)
            if attentes.count == 1 { avancer() }
        }
    }

    private func avancer() {
        guard !attentes.isEmpty else { return }
        switch droit {
        case "ask": gps.requestWhenInUseAuthorization()
        case "no": finir(.failure(Refus.refuse))
        default: gps.requestLocation()
        }
    }

    private func finir(_ resultat: Result<CLLocation, any Error>) {
        let toutes = attentes
        attentes = []
        toutes.forEach { $0.resume(with: resultat) }
    }

    func locationManagerDidChangeAuthorization(_ gps: CLLocationManager) {
        if droit != "ask" { avancer() }
    }

    func locationManager(_ gps: CLLocationManager, didUpdateLocations lieux: [CLLocation]) {
        if let ici = lieux.last { finir(.success(ici)) }
    }

    func locationManager(_ gps: CLLocationManager, didFailWithError raison: any Error) {
        finir(.failure((raison as? CLError)?.code == .denied ? Refus.refuse : Refus.absent))
    }
}

/// Un son du microphone, rendu en `data:audio/mp4`.
@MainActor
final class Micro {
    func enregistrer(secondes: Double) async throws -> String {
        guard await AVAudioApplication.requestRecordPermission() else { throw Refus.refuse }
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playAndRecord, options: [.defaultToSpeaker])
        try session.setActive(true)
        defer { try? session.setActive(false, options: .notifyOthersOnDeactivation) }
        let fichier = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString + ".m4a")
        defer { try? FileManager.default.removeItem(at: fichier) }
        let prise = try AVAudioRecorder(url: fichier, settings: [
            AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 22050, AVNumberOfChannelsKey: 1, AVEncoderBitRateKey: 32000,
        ])
        guard prise.record(forDuration: secondes) else { throw Refus.absent }
        try await Task.sleep(for: .seconds(secondes + 0.2))
        prise.stop()
        return "data:audio/mp4;base64," + (try Data(contentsOf: fichier)).base64EncodedString()
    }
}

/// Les secrets de l'application, dans le trousseau d'iOS : lisibles après le premier déverrouillage,
/// sur cet appareil seulement.
enum Coffre {
    private static func boite(_ nom: String) -> [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: Bundle.main.bundleIdentifier ?? "ryflow", kSecAttrAccount: nom]
    }

    static func ranger(_ nom: String, _ texte: String) throws {
        jeter(nom)
        var neuve = boite(nom)
        neuve[kSecValueData] = Data(texte.utf8)
        neuve[kSecAttrAccessible] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        guard SecItemAdd(neuve as CFDictionary, nil) == errSecSuccess else { throw Refus.absent }
    }

    static func lire(_ nom: String) throws -> String {
        var quoi = boite(nom)
        quoi[kSecReturnData] = true
        var lu: CFTypeRef?
        switch SecItemCopyMatching(quoi as CFDictionary, &lu) {
        case errSecSuccess: return String(decoding: lu as? Data ?? Data(), as: UTF8.self)
        case errSecItemNotFound: throw Refus.vide
        default: throw Refus.absent
        }
    }

    static func jeter(_ nom: String) {
        SecItemDelete(boite(nom) as CFDictionary)
    }
}

/// Une personne du carnet, que l'on choisit : l'application ne voit que celle-là.
@MainActor
final class Carnet: NSObject, @preconcurrency CNContactPickerDelegate {
    private var attente: CheckedContinuation<[String: String], any Error>?

    func choisir(sur page: Page) async throws -> [String: String] {
        guard attente == nil else { throw Refus.absent }
        let carnet = CNContactPickerViewController()
        carnet.delegate = self
        return try await withCheckedThrowingContinuation { suite in
            attente = suite
            page.present(carnet, animated: true)
        }
    }

    private func finir(_ resultat: Result<[String: String], any Error>) {
        attente?.resume(with: resultat)
        attente = nil
    }

    func contactPickerDidCancel(_ carnet: CNContactPickerViewController) {
        finir(.failure(Refus.annule))
    }

    func contactPicker(_ carnet: CNContactPickerViewController, didSelect qui: CNContact) {
        finir(.success([
            "name": CNContactFormatter.string(from: qui, style: .fullName) ?? qui.organizationName,
            "phone": qui.phoneNumbers.first?.value.stringValue ?? "",
            "email": qui.emailAddresses.first.map { $0.value as String } ?? "",
        ]))
    }
}
