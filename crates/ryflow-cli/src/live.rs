//! Une application qui réagit : son code RYTHME tourne dans le navigateur,
//! dans un îlot de FACILE. RYFLOW n'a pas d'autre moteur à lui.

use crate::web::Purpose;
use ryflow_core::{Backdrop, Error, FACILE, Material, Profile, Project, Result};
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Le dossier de ce qui rend la page vivante, dans la version Web.
pub const FOLDER: &str = "_ryflow";

/// Une petite application FACILE autour de l'îlot : elle le vérifie, et donne
/// les fichiers du navigateur.
const HOST: &str = "# Écrit par RYFLOW : vérifie l'îlot et donne les fichiers de FACILE.
use client/app

app(\"RYFLOW\") |> on_get(\"/\" fn(req) = page({title: \"RYFLOW\"} [island(app.component {})]))
";
/// L'îlot autour de l'application, après `_cle`, `_retient`, `_garder`, `_arriver`, `_ecrans`,
/// `_themes`, `_accents`, `_verres`, `_fenetres`,
/// `_journal` et `_serveurs`.
///
/// Au retour des données gardées, un champ inconnu de `init`, ou d'une autre
/// sorte, est laissé : il vient d'une autre version de l'application.
const COMPONENT: &str = "
fn _revenu(etat garde) = fold(entries(garde) etat fn(e [nom valeur]) = match get(e nom)
  Some(avant) if type_of(avant) == type_of(valeur) -> put(e nom valeur)
  _ -> e
end)

# Une adresse ne porte que des textes : \"3\" et 3 sont le même écran.
fn _net(etat) = if _ecrans then {..etat screen: etat.screen |> map(fn(x) = \"{x}\")} else etat

fn _etat(rendu) = match rendu
  {ryflow_ask: _liste state} -> state
  _ -> rendu
end

fn _demandes(rendu) = match rendu
  {ryflow_ask state: _reste} -> ryflow_ask
  _ -> []
end

# Le serveur de l'application, ou un serveur que project.ryflow déclare.
fn _permis(adresse) = _rendu.sure(adresse) and (
  not starts_with(adresse \"https://\") or contains(_serveurs split_by(remove_prefix(adresse \"https://\") \"[/?#]\")[0])
)

# La première erreur d'un programme, et sa ligne chez celui qui l'a écrit.
fn _erreur(dit avant) = do
  # Des avertissements peuvent passer avant elle.
  dites = lines(dit) |> filter(fn(l) = trim(l) != \"\")
  suite = match drop_while(dites fn(l) = find_all(l \"\\\\[E[0-9]\") == [])
    [] -> dites
    reste -> reste
  end
  premiere = unwrap_or(first(suite) \"\")
  ligne = match captures_all(join(suite \"\\n\") \"essai\\\\.ry:([0-9]+):\")
    [[_ n] .._reste] -> unwrap_or(parse_int(n) 0) - avant
    _ -> 0
  end
  Err({message: match split(premiere \": \")
    [_ mot ..mots] -> join([mot] + mots \": \")
    _ -> premiere
  end line: max([ligne 0])})
end

# `use ryflow/ui` donne la vraie bibliothèque, écrite avant le programme.
fn _executer(programme) = do
  dites = lines(programme)
  pris = _biblios |> filter(fn([nom _]) = any(dites fn(l) = trim(l) == \"use ryflow/{nom}\")) |> map(fn([_ bloc]) = bloc)
  avant = join(pris \"\")
  reste = join(dites |> map(fn(l) = if any(_biblios fn([nom _]) = trim(l) == \"use ryflow/{nom}\") then \"\" else l) \"\\n\")
  r = evaluate(avant + reste)
  if r.ok then Ok(r.output) else _erreur(r.errors len(lines(avant)))
end

fn _envoi(d) = if d.method == \"wait\" then [after(round(d.body * 1000) [:reponse d.n ()])] else if contains(_appareil d.method) then [send_json(\"post\" \"ryflow:{d.method}\" d.body fn(r) = [:reponse d.n r])] else if d.method == \"run\" then [after(0 [:reponse d.n _executer(d.body)])] else if not _permis(d.to) then [after(0 [:reponse d.n Err(\"forbidden\")])] else [
  if d.method == \"get\" then fetch_json(d.to fn(r) = [:reponse d.n r]) else send_json(d.method d.to d.body fn(r) = [:reponse d.n r])
  after(20000 [:reponse d.n Err(\"timeout\")])
]

# Ce que dit chaque navigateur quand le serveur ne répond pas.
_coupures = [
  \"Failed to fetch\" \"Load failed\" \"NetworkError when attempting to fetch resource.\" \"The network connection was lost.\"
  \"The Internet connection appears to be offline.\" \"A server with the specified hostname could not be found.\" \"Could not connect to the server.\"
]

fn _raison(resultat) = match resultat
  Err(dit) if contains(_coupures dit) -> Err(\"network\")
  _ -> resultat
end

# La fenêtre ouverte. Une application qui n'en a jamais ne la cherche pas.
fn _fenetre(etat) = if _fenetres then _rendu.fenetre(_app.view(etat)) else None

# Ce que rend la fermeture de la fenêtre : l'état, et ses demandes.
fn _fermee(etat) = match _fenetre(etat)
  Some({events: {close}}) -> match close
    [action valeur] -> _app.act(etat action valeur)
    action -> _app.act(etat action ())
  end
  _ -> etat
end

# Ce qui suit un appel de `init` ou de `act` : l'état, ce qu'il faut garder,
# l'écran à ouvrir et les demandes à envoyer.
fn _suite(monde rendu effets avant_lui = []) = do
  suivant = _net(_etat(rendu))
  bouge = _ecrans and suivant.screen != monde.etat.screen
  arrivee = if bouge then _arriver(suivant) else suivant
  etat = _net(_etat(arrivee))
  avant = _fenetre(monde.etat)
  apres = _fenetre(etat)
  ouvre = avant == None and apres != None
  demandes = enumerate(avant_lui + _demandes(rendu) + _demandes(arrivee)) |> map(fn([i d]) = {..d n: monde.numero + i})
  with_effects({..monde etat: etat lien: false neuf: monde.neuf or bouge ouvreur: if ouvre then monde.geste else monde.ouvreur numero: monde.numero + len(demandes) attente: monde.attente + demandes} [
    ..effets
    ..(if _garder(etat) == _garder(monde.etat) then [] else [save(_cle _garder(etat))])
    ..(if bouge then [navigate(_rendu.ecrire(etat.screen) {reload: false}) focus(\"h1\")] else [])
    # Une fenêtre prend le focus, puis le rend au bouton qui l'a ouverte.
    ..(if ouvre then [focus(\"[role=dialog]\")] else if avant != None and apres == None and not bouge then [focus(\"[data-retour]\")] else [])
    ..flat_map(demandes _envoi)
  ])
end

fn init(props) = do
  rendu = _app.init()
  _suite({etat: _etat(rendu) lien: false neuf: false arrive: false geste: () ouvreur: () numero: 0 attente: []} rendu [
    ..(if not _retient then [] else [load(_cle fn(garde) = [:garde garde])])
    ..(if _ecrans then [location(fn(lieu) = [:lieu lieu.hash])] else [])
  ])
end

# Avec le profil debug, chaque message et l'état qui suit vont dans la console.
fn _note(titre valeur) = if _journal then print(\"{titre} : {inspect(valeur)}\") else ()

fn update(monde message) = do
  _note(\"message\" message)
  _apres(monde message)
end

fn _apres(monde message) = match message
  [:garde Some(garde)] -> if type_of(garde) == \"Record\" then {..monde etat: _revenu(monde.etat garde)} else monde
  [:garde None] -> monde
  [:lien _] -> {..monde lien: true}
  [:lieu ancre] -> do
    ecran = _rendu.lire(ancre)
    meme = ecran == monde.etat.screen
    if meme and monde.arrive then {..monde lien: false} else do
      # Une fenêtre se ferme avec l'écran qu'elle couvrait.
      ferme = if meme then monde.etat else _fermee(monde.etat)
      etat = {.._etat(ferme) screen: ecran}
      # Un lien touché mène en haut ; le bouton Retour rend la place d'avant.
      ici = {..monde etat: etat lien: false neuf: monde.neuf or not meme arrive: true}
      _suite(ici _arriver(etat) (if monde.lien then [focus(\"h1\")] else []) _demandes(ferme))
    end
  end
  # Une seule réponse compte : la première, du serveur ou du délai.
  [:reponse n resultat] -> match find(monde.attente fn(d) = d.n == n)
    None -> monde
    Some(d) -> do
      recu = if d.method == \"wait\" then time() else _raison(resultat)
      reste = {..monde attente: monde.attente |> filter(fn(x) = x.n != n)}
      if d.action == \"\" then reste else _suite(reste _app.act(monde.etat d.action (if d.value == () then recu else [d.value recu])) [])
    end
  end
  [:rien _] -> monde
  [action valeur] -> _suite({..monde geste: message} _app.act(monde.etat action valeur) [])
end

# Chaque écran a sa clé : rien n'y reste de l'écran d'avant.
fn view(monde) = do
  _note(\"état\" monde.etat)
  vue = _rendu.ecran(_app.view(monde.etat) (if _ecrans then monde.etat.screen else ()) monde.ouvreur)
  mode = if _themes and monde.etat.theme != \"system\" then {\"data-mode\": \"{monde.etat.theme}\"} else {}
  teinte = if _accents and monde.etat.accent != \"\" then {\"data-accent\": \"{monde.etat.accent}\"} else {}
  sobre = if _verres and not monde.etat.glass then {\"data-glass\": \"false\"} else {}
  neuf = if monde.neuf then {key: _rendu.ecrire(monde.etat.screen) \"data-neuf\": \"\"} else {}
  {..vue attrs: {..vue.attrs ..mode ..teinte ..sobre ..neuf}}
end

component = {name: \"app\" init update view}
";

/// Pendant `ryflow dev`, l'état passe à l'application refaite : ses champs que le JSON rend
/// tels quels, sauf l'écran, qui suit l'adresse. Un champ devenu d'une autre sorte repart de `init`.
const HOT: [(&str, &str); 3] = [
    ("_journal = false", "_journal = true  # "),
    (
        "    ..effets\n",
        "    ..(if etat == monde.etat then [] else [save(\"ryflow:dev\" from_entries(entries(etat) |> filter(fn([nom valeur]) = nom != \"screen\" and parse_json(to_json(valeur)) == Ok(valeur))) {storage: :session})])\n",
    ),
    ("    ..(if _ecrans then [location(", "    load(\"ryflow:dev\" fn(garde) = [:garde garde] {storage: :session})\n"),
];

/// Dans l'aperçu du Studio, chaque élément dit quel composant du code l'a donné ; aussi quand
/// l'application exécute du code écrit chez elle, comme l'atelier et le Studio du site.
const ATTRIBUTES: &str = "  id: unwrap_or(get(vue \"id\") ())\n";
const SOURCE: &str = "  \"data-source\": unwrap_or(get(vue \"source\") ())\n";

/// Ce qu'il faut écrire dans la page pour qu'elle vive.
pub struct Files {
    /// L'adresse du programme.
    pub program: String,
    /// L'adresse du script.
    pub script: String,
    /// L'adresse de son moteur.
    pub engine: String,
    /// L'adresse de ce qui courbe le fond sous le verre, s'il y en a.
    pub glass: Option<String>,
}

/// Où le script de FACILE envoie toutes ses requêtes, et ce que RYFLOW y ajoute.
const REQUEST: &str = "const r = await fetch(url, init);";

/// Là où FACILE compile son moteur, et ce qui veille à ce qu'il arrive.
const ENGINE: &str = "result = await WebAssembly.instantiateStreaming(fetch(WASM_URL), imports);";
const WATCH: &str = include_str!("moteur.js");
/// Ce que le doigt fait bouger.
const TOUCH: &str = include_str!("toucher.js");
const DEVICE: &str = include_str!("appareil.js");
const BRIDGE: &str = include_str!("pont.js");

/// Ce qui courbe le fond sous le verre, et ce qui montre qu'une application s'en sert.
const GLASS: &str = include_str!("verre.js");
const BENDING: [&str; 4] = ["\"liquid\"", "\"ultra\"", "\"vibrant\"", "refraction:"];

/// Ce que l'état de l'application décide elle-même : son écran, ses couleurs, sa couleur principale, son verre.
#[derive(Debug, Clone, Copy)]
pub struct State {
    pub screens: bool,
    pub themes: bool,
    pub accents: bool,
    pub glasses: bool,
    /// Pour qui elle est écrite.
    pub purpose: Purpose,
}

/// Écrit ce qui rend la page vivante, et ce que la page doit en
/// savoir ; rien pour une application qui ne réagit pas.
pub fn build(project: &Project, state: State, profile: Profile) -> Result<Option<Files>> {
    let folder = project.root().join(state.purpose.folder()).join(FOLDER);
    if !ryflow_rythme::is_live(project)? {
        if folder.exists() {
            fs::remove_dir_all(&folder).map_err(|e| Error::io(&folder, e))?;
        }
        return Ok(None);
    }
    let State { screens, themes, accents, glasses, purpose } = state;
    let studio = purpose == Purpose::Studio;
    let (key, keep) = if ryflow_rythme::keeps(project)? {
        // L'identifiant ne contient que des lettres, des chiffres et des points.
        (format!("\"{}\"", project.manifest.app.id), "_app.keep(etat)")
    } else {
        ("\"\"".to_string(), "()")
    };
    let enter = if ryflow_rythme::enters(project)? { "_app.enter(etat)" } else { "etat" };
    // Des noms vérifiés : des lettres, des chiffres, des tirets et des points.
    let servers: Vec<String> = project.manifest.network.servers.iter().map(|s| format!("\"{s}\"")).collect();
    let servers = servers.join(" ");
    let kept = key != "\"\"";
    let ryflow_rythme::Bundled { code: bundle, kinds } =
        if studio { ryflow_rythme::marked_bundle(project) } else { ryflow_rythme::bundle(project) }?;
    let render = ryflow_rythme::reachable(&ryflow_render_web::live(kinds.as_ref()), &ryflow_render_web::LIVE_ENTRIES);
    // Une fois dans ryflow/ui ; davantage, et l'application s'en sert.
    let dialogs = bundle.matches("dialog(").count() > 1;
    // Un programme écrit dans l'application peut lui aussi dessiner des écrans.
    let libraries = if bundle.contains("method: \"run\"") {
        let text = |t: &str| ryflow_ui_ir::Value::from(t).to_rythme();
        ryflow_rythme::embedded().iter().map(|(name, block)| format!("[{} {}]", text(name), text(block))).collect::<Vec<_>>().join(" ")
    } else {
        String::new()
    };
    let log = profile == Profile::Debug;
    let device = ryflow_rythme::DEVICE.map(|m| format!("\"{m}\"")).join(" ");
    let program = format!(
        "# Écrit par RYFLOW : l'application en un seul fichier.\n\n{}_rendu = do\n{}{{ecran: ecran lire: lire ecrire: ecrire sure: sure fenetre: fenetre}}\nend\n\n_cle = {key}\n_retient = {kept}\n_ecrans = {screens}\n_themes = {themes}\n_accents = {accents}\n_verres = {glasses}\n_fenetres = {dialogs}\n_journal = {log}\n_serveurs = [{servers}]\n_biblios = [{libraries}]\n_appareil = [{device}]\nfn _garder(etat) = {keep}\nfn _arriver(etat) = {enter}\n{COMPONENT}",
        bundle, render
    );
    let program =
        if purpose.is_live() { HOT.iter().fold(program, |p, (at, more)| p.replacen(at, &format!("{more}{at}"), 1)) } else { program };
    let program = if studio || !libraries.is_empty() { program.replacen(ATTRIBUTES, &format!("{ATTRIBUTES}{SOURCE}"), 1) } else { program };
    let program = if profile.is_release() { ryflow_rythme::without_comments(&program) } else { program };
    project.write("build/live/app.ry", HOST)?;
    project.write("build/live/client/app.ry", &program)?;
    let checked = FACILE.run(project.root(), &["check", "build/live"], Duration::from_secs(60))?;
    if !checked.ok {
        return Err(Error::Program(format!("{}{}", checked.stdout, checked.stderr).trim().to_string()));
    }
    let (script, wasm) = runtime(project)?;
    let engine = address("facile.wasm", wasm);
    let beside = format!("new URL(\"{}\", import.meta.url)", engine.trim_start_matches(FOLDER).trim_start_matches('/'));
    // L'application marche dans n'importe quel dossier : le script cherche son moteur à côté de lui.
    let mut script = String::from_utf8_lossy(script).replace("\"/_facile/facile.wasm\"", &beside);
    // Un programme écrit dans l'application peut tout demander : elle décide ce qu'elle transmet.
    let shares = !libraries.is_empty() || ryflow_rythme::DEVICE.iter().any(|m| program.contains(&format!("method: \"{m}\"")));
    ryflow_rythme::allowed(project, |m| program.contains(&format!("method: \"{m}\"")))?;
    let native = purpose == Purpose::Native;
    let who = match (shares, native) {
        (true, true) => "(url.startsWith(\"ryflow:\") ? ryflowAppareil : url.startsWith(\"/\") ? ryflowServeur : fetch)(url, init)",
        (true, false) => "(url.startsWith(\"ryflow:\") ? ryflowAppareil : fetch)(url, init)",
        (false, true) => "(url.startsWith(\"/\") ? ryflowServeur : fetch)(url, init)",
        (false, false) => "fetch(url, init)",
    };
    script = script.replace(REQUEST, &REQUEST.replace("fetch(url, init)", who));
    if script.contains(ENGINE) {
        script = script.replace(ENGINE, "result = await ryflowMoteur(imports);");
        script.push_str(WATCH);
    }
    if native {
        script.push_str(BRIDGE);
    }
    if shares {
        // Un nom et une version vérifiés : des lettres, des chiffres et des points.
        let app = &project.manifest.app;
        script.push_str(&format!("const RYFLOW = {{ id: \"{}\", version: \"{}\" }};\n", app.id, app.version));
        script.push_str(DEVICE);
    }
    if !script.contains("import.meta.url") || ((shares || native) && !script.contains(who)) {
        return Err(Error::tool(FACILE.name, "cette version charge son moteur autrement : mettez RYFLOW à jour"));
    }
    script.push_str(TOUCH);
    let light = |code: &str| if profile.is_release() { ryflow_assets::script(code) } else { code.to_string() };
    let (script, bend) = (light(&script), light(GLASS));
    fs::create_dir_all(&folder).map_err(|e| Error::io(&folder, e))?;
    for (name, bytes) in [("app.ry", program.as_bytes()), ("facile.js", script.as_bytes()), ("facile.wasm", wasm)] {
        let path = folder.join(name);
        fs::write(&path, bytes).map_err(|e| Error::io(&path, e))?;
    }
    let theme = &project.manifest.theme;
    let bends = theme.backdrop == Backdrop::Color
        && (glasses || theme.glass != Some(false))
        && (theme.material.is_some_and(Material::bends) || BENDING.iter().any(|m| bundle.contains(m)));
    let path = folder.join("verre.js");
    if bends {
        fs::write(&path, &bend).map_err(|e| Error::io(&path, e))?;
    } else if path.exists() {
        fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
    }
    let glass = bends.then(|| address("verre.js", bend.as_bytes()));
    let (program, script) = (address("app.ry", program.as_bytes()), address("facile.js", script.as_bytes()));
    Ok(Some(Files { program, script, engine, glass }))
}

/// Une adresse qui change avec le contenu : le navigateur ne garde jamais un ancien fichier.
pub fn address(name: &str, bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{FOLDER}/{name}?v={:016x}", hasher.finish())
}

/// Le serveur, arrêté quoi qu'il arrive.
pub struct Server(pub Child);

impl Server {
    /// L'arrête et attend sa fin.
    pub fn stop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

/// `facile.js` et `facile.wasm`, demandés à FACILE : ce sont toujours ceux de la version installée.
/// Une seule fois : `ryflow dev` refait l'application à chaque changement, pas le moteur.
fn runtime(project: &Project) -> Result<&'static (Vec<u8>, Vec<u8>)> {
    static RUNTIME: OnceLock<(Vec<u8>, Vec<u8>)> = OnceLock::new();
    if let Some(known) = RUNTIME.get() {
        return Ok(known);
    }
    let read = fetch(project)?;
    Ok(RUNTIME.get_or_init(|| read))
}

fn fetch(project: &Project) -> Result<(Vec<u8>, Vec<u8>)> {
    let broken = |e: std::io::Error| Error::tool(FACILE.name, e.to_string());
    let port = TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map_err(broken)?.port();
    let mut command = FACILE.command();
    command.args(["serve", "build/live"]).current_dir(project.root()).env("PORT", port.to_string());
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let _server = Server(FACILE.spawn(&mut command)?);
    let end = Instant::now() + Duration::from_secs(20);
    let script = loop {
        match get(port, "/_facile/facile.js") {
            Ok(script) => break script,
            Err(e) if Instant::now() > end => return Err(broken(e)),
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    Ok((script, get(port, "/_facile/facile.wasm").map_err(broken)?))
}

/// Le contenu d'une adresse du serveur local.
fn get(port: u16, path: &str) -> std::io::Result<Vec<u8>> {
    let wrong = |what: &str| std::io::Error::other(format!("{path} : {what}"));
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    write!(stream, "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte)?;
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
    if !head.starts_with("http/1.1 200") {
        return Err(wrong("pas trouvé"));
    }
    let length = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|n| n.trim().parse().ok());
    let mut body = vec![0; length.ok_or_else(|| wrong("longueur inconnue"))?];
    stream.read_exact(&mut body)?;
    Ok(body)
}
