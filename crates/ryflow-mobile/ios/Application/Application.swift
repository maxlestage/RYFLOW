import UIKit
import UserNotifications
import WebKit

/// L'hôte natif d'une application RYFLOW : il montre son interface, prise dans l'application
/// elle-même, et répond à ce qu'elle demande à l'appareil.
@main
final class Application: UIResponder, UIApplicationDelegate, UNUserNotificationCenterDelegate {
    func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        UNUserNotificationCenter.current().delegate = self
        return true
    }

    func application(_ application: UIApplication, configurationForConnecting session: UISceneSession, options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let scene = UISceneConfiguration(name: nil, sessionRole: session.role)
        scene.delegateClass = Scene.self
        return scene
    }

    /// Une notification se montre aussi quand l'application est ouverte.
    nonisolated func userNotificationCenter(_ centre: UNUserNotificationCenter, willPresent notification: UNNotification,
                                            withCompletionHandler suite: @escaping (UNNotificationPresentationOptions) -> Void) {
        suite([.banner, .list, .sound])
    }

    /// La toucher ouvre l'écran qu'elle donne.
    nonisolated func userNotificationCenter(_ centre: UNUserNotificationCenter, didReceive reponse: UNNotificationResponse,
                                            withCompletionHandler suite: @escaping () -> Void) {
        let ecran = reponse.notification.request.content.userInfo["to"] as? String ?? ""
        Task { @MainActor in Page.ouvrirBientot(ecran: ecran) }
        suite()
    }
}

final class Scene: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions) {
        guard let scene = scene as? UIWindowScene else { return }
        let fenetre = UIWindow(windowScene: scene)
        let lien = options.urlContexts.first?.url ?? options.userActivities.first?.webpageURL
        fenetre.rootViewController = Page(ecran: lien.map(Page.ecran(de:)) ?? "")
        fenetre.makeKeyAndVisible()
        window = fenetre
    }

    func scene(_ scene: UIScene, openURLContexts contextes: Set<UIOpenURLContext>) {
        if let lien = contextes.first?.url { Page.actuelle?.ouvrir(ecran: Page.ecran(de: lien)) }
    }

    func scene(_ scene: UIScene, continue activite: NSUserActivity) {
        if let lien = activite.webpageURL { Page.actuelle?.ouvrir(ecran: Page.ecran(de: lien)) }
    }
}

/// La page de l'application, plein écran.
final class Page: UIViewController, WKNavigationDelegate, WKUIDelegate {
    static weak var actuelle: Page?
    /// L'écran demandé avant que la page existe : l'application s'ouvre par une notification.
    private static var attendu = ""
    static let origine = "ryflow://application"

    private let premier: String
    private let pont = Pont()
    private let fichiers = Fichiers()
    private var visites = 0
    private(set) lazy var vue = WKWebView(frame: .zero, configuration: reglages())

    init(ecran: String) {
        premier = ecran
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    private func reglages() -> WKWebViewConfiguration {
        let reglages = WKWebViewConfiguration()
        reglages.setURLSchemeHandler(fichiers, forURLScheme: "ryflow")
        reglages.userContentController.addScriptMessageHandler(pont, contentWorld: .page, name: "ryflow")
        reglages.allowsInlineMediaPlayback = true
        return reglages
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        Page.actuelle = self
        pont.page = self
        view.backgroundColor = UIColor(named: "Fond")
        vue.isOpaque = false
        vue.backgroundColor = .clear
        vue.navigationDelegate = self
        vue.uiDelegate = self
        // L'interface tient compte elle-même de l'encoche et des bords ronds.
        vue.scrollView.contentInsetAdjustmentBehavior = .never
        vue.allowsBackForwardNavigationGestures = true
        vue.allowsLinkPreview = false
        #if DEBUG
        vue.isInspectable = true
        #endif
        vue.frame = view.bounds
        vue.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(vue)
        charger(premier.isEmpty && Page.attendu.hasPrefix("#/") ? Page.attendu : premier)
        Page.attendu = ""
    }

    private func charger(_ ecran: String) {
        if let adresse = URL(string: Page.origine + "/index.html" + ecran) { vue.load(URLRequest(url: adresse)) }
    }

    /// L'écran d'un lien, comme `#/tache/3` : celui après `#`, ou `app.exemple://tache/3`.
    static func ecran(de lien: URL) -> String {
        if let ancre = lien.fragment(percentEncoded: true) { return "#" + ancre }
        guard let genre = lien.scheme, !genre.hasPrefix("http") else { return "" }
        return "#" + (lien.host(percentEncoded: true).map { "/" + $0 } ?? "") + lien.path(percentEncoded: true)
    }

    static func ouvrirBientot(ecran: String) {
        if let actuelle { actuelle.ouvrir(ecran: ecran) } else { attendu = ecran }
    }

    func ouvrir(ecran: String) {
        guard ecran.hasPrefix("#/") else { return }
        vue.callAsyncJavaScript("location.hash = ecran", arguments: ["ecran": String(ecran.dropFirst())], in: nil, in: .page)
    }

    /// Un site s'ouvre dans le navigateur, jamais à la place de l'application.
    func webView(_ vue: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy {
        guard let adresse = action.request.url else { return .cancel }
        if adresse.absoluteString.hasPrefix(Page.origine + "/") { return .allow }
        if ["https", "mailto", "tel", "sms"].contains(adresse.scheme) { await UIApplication.shared.open(adresse) }
        return .cancel
    }

    /// Le système a repris la mémoire de la page : elle se rouvre, avec ce qu'elle garde.
    func webViewWebContentProcessDidTerminate(_ vue: WKWebView) {
        charger(vue.url?.fragment(percentEncoded: true).map { "#" + $0 } ?? "")
    }

    func webView(_ vue: WKWebView, didFinish navigation: WKNavigation!) {
        visites += 1
        let visite = visites
        Task { await demarrer(visite) }
        #if DEBUG
        essayer()
        #endif
    }

    /// Une interface qui vit est la bonne ; une interface reçue qui ne démarre pas en vingt secondes rend sa place.
    /// Seul compte le temps où on la voit, même sous une fenêtre du système.
    private func demarrer(_ visite: Int) async {
        let vit = "return document.querySelector('[data-src]') === null || document.querySelector('[data-live]') !== null"
        let horloge = ContinuousClock()
        var visible = Duration.zero, avant = horloge.now
        while visible < .seconds(20) {
            if (try? await vue.callAsyncJavaScript(vit, arguments: [:], in: nil, contentWorld: .defaultClient)) as? Bool == true {
                MiseAJour.vivante()
                await MiseAJour.chercher(avant: fichiers.racine)
                return
            }
            try? await Task.sleep(for: .milliseconds(500))
            guard visite == visites else { return }
            let ici = horloge.now
            // Au plus deux secondes par tour : une machine endormie n'a rien montré.
            if UIApplication.shared.applicationState != .background { visible += min(avant.duration(to: ici), .seconds(2)) }
            avant = ici
        }
        guard fichiers.racine != MiseAJour.interne else { return }
        fichiers.racine = MiseAJour.abandonner()
        #if DEBUG
        print("RYFLOW : la version reçue ne démarre pas, retour à \(fichiers.racine.lastPathComponent)")
        fflush(stdout)
        #endif
        charger("")
    }

    #if DEBUG
    /// Une page qui ne s'ouvre pas le dit : un essai muet n'apprend rien.
    func webView(_ vue: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError erreur: any Error) {
        print("RYFLOW ESSAI : la page ne s'ouvre pas : \(erreur)")
        fflush(stdout)
    }

    /// Les essais : `-ryflowEssai "du JavaScript"` s'exécute quand l'application vit, et dit son résultat.
    private func essayer() {
        guard let essai = UserDefaults.standard.string(forKey: "ryflowEssai") else { return }
        Task {
            let dit = try? await vue.callAsyncJavaScript(essai, arguments: [:], in: nil, contentWorld: .page)
            print("RYFLOW ESSAI : \(dit.map { "\($0)" } ?? "a échoué")")
            fflush(stdout)
        }
    }
    #endif
}

/// Les fichiers de l'interface, rangés dans l'application.
final class Fichiers: NSObject, WKURLSchemeHandler {
    private static let genres = [
        "html": "text/html; charset=utf-8", "js": "text/javascript; charset=utf-8", "css": "text/css; charset=utf-8",
        "ry": "text/plain; charset=utf-8", "json": "application/json; charset=utf-8", "wasm": "application/wasm",
        "webmanifest": "application/manifest+json", "svg": "image/svg+xml", "png": "image/png", "jpg": "image/jpeg",
        "jpeg": "image/jpeg", "webp": "image/webp", "avif": "image/avif", "gif": "image/gif", "mp4": "video/mp4",
        "mp3": "audio/mpeg", "m4a": "audio/mp4", "woff2": "font/woff2", "ttf": "font/ttf", "otf": "font/otf",
    ]
    /// Celle rangée dans l'application, ou une plus récente reçue depuis.
    var racine = MiseAJour.dossier()

    func webView(_ vue: WKWebView, start tache: any WKURLSchemeTask) {
        guard let adresse = tache.request.url else { return }
        let chemin = adresse.path(percentEncoded: false)
        let fichier = racine.appending(path: chemin == "/" ? "index.html" : chemin).standardizedFileURL
        // Rien ne sort du dossier de l'interface.
        guard MiseAJour.contient(racine, fichier), let tout = try? Data(contentsOf: fichier, options: .mappedIfSafe) else {
            repondre(tache, adresse, 404, ["Content-Type": "text/plain; charset=utf-8"], Data())
            return
        }
        var entetes = ["Content-Type": Self.genres[fichier.pathExtension] ?? "application/octet-stream", "Cache-Control": "no-cache"]
        // Un lecteur de vidéo ou de son demande un fichier par morceaux.
        if let demande = tache.request.value(forHTTPHeaderField: "Range"), let bornes = demande.wholeMatch(of: /bytes=(\d{1,10})-(\d{0,10})/),
           let de = Int(bornes.1), de < tout.count {
            let fin = min(Int(bornes.2) ?? tout.count - 1, tout.count - 1)
            guard de <= fin else { return repondre(tache, adresse, 416, entetes, Data()) }
            entetes["Content-Range"] = "bytes \(de)-\(fin)/\(tout.count)"
            entetes["Accept-Ranges"] = "bytes"
            repondre(tache, adresse, 206, entetes, tout.subdata(in: de..<(fin + 1)))
        } else {
            repondre(tache, adresse, 200, entetes, tout)
        }
    }

    private func repondre(_ tache: any WKURLSchemeTask, _ adresse: URL, _ code: Int, _ entetes: [String: String], _ contenu: Data) {
        var entetes = entetes
        entetes["Content-Length"] = "\(contenu.count)"
        guard let reponse = HTTPURLResponse(url: adresse, statusCode: code, httpVersion: "HTTP/1.1", headerFields: entetes) else { return }
        tache.didReceive(reponse)
        tache.didReceive(contenu)
        tache.didFinish()
    }

    func webView(_ vue: WKWebView, stop tache: any WKURLSchemeTask) {}
}
