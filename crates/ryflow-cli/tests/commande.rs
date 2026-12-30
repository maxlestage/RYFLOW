//! La commande `ryflow`, sur de vrais projets, avec les vrais `rythme` et `facile`.

use std::error::Error;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

type Outcome = Result<(), Box<dyn Error>>;

fn ryflow(folder: &Path, words: &[&str]) -> Result<(bool, String), Box<dyn Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_ryflow")).args(words).current_dir(folder).output()?;
    Ok((output.status.success(), String::from_utf8(output.stdout)? + &String::from_utf8(output.stderr)?))
}

fn project(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder)?;
    let (ok, said) = ryflow(&folder, &["new", "Carnet"])?;
    assert!(ok, "{said}");
    Ok(folder.join("Carnet"))
}

/// Une application qui ne réagit pas : un seul écran.
fn write_view(project: &Path, view: &str) -> Outcome {
    Ok(fs::write(project.join("src/app.ry"), format!("use ryflow/ui\nfn view() = {view}\n"))?)
}

#[test]
fn un_projet_neuf_marche_de_bout_en_bout() -> Outcome {
    let project = project("neuf")?;
    for words in [&["check"][..], &["test"], &["build"], &["doctor"]] {
        let (ok, said) = ryflow(&project, words)?;
        assert!(ok, "{words:?} : {said}");
    }
    assert!(fs::read_to_string(project.join("build/web/index.html"))?.contains("<h1 tabindex=\"-1\">Bonjour</h1>"));
    Ok(())
}

/// Le contrat de l'éditeur visuel : code → UI IR → code redonne la même UI IR.
#[test]
fn le_code_reecrit_donne_la_meme_interface() -> Outcome {
    let project = project("aller_retour")?;
    write_view(
        &project,
        r#"ui.column({gap: 4.5 align: :center} [
  ui.heading("Guillemets \" accolades \{x\} barre \\ é 日本 \n ligne")
  ui.row({} [ui.field("Nom") |> ui.on_change("nommer") ui.field("Ville" "") |> ui.on_submit("aller") ui.toggle("Oui" false) |> ui.on_change("cocher" 3)])
  ui.glass_card({material: :liquid opacity: 0.25} [ui.image("assets/a.png" "") ui.link("Site" "https://exemple.fr/?a=1&b=2")])
  ui.tab_bar([ui.link("Un" "/") ui.link("Deux" "/deux" "main")])
  ui.button("Aller" "quiet") |> ui.on_press("aller" "là \"bas\"") |> ui.named("aller")
  ui.paragraph("")
])"#,
    )?;
    let (ok, first) = ryflow(&project, &["ir"])?;
    assert!(ok, "{first}");
    let (ok, code) = ryflow(&project, &["ir", "--rythme"])?;
    assert!(ok, "{code}");
    write_view(&project, &code)?;
    assert_eq!(ryflow(&project, &["ir"])?, (true, first));
    Ok(())
}

#[test]
fn les_erreurs_disent_ou_et_quoi() -> Outcome {
    let project = project("erreurs")?;
    for (view, expected) in [
        ("ui.column({gpa: 1} [])", "pas de propriété `gpa` ici ; celles de column : gap, padding, align"),
        ("ui.column({} [ui.button(\"\")])", "column > button[0] : `label` attend un texte"),
        ("ui.column({} [])\nfn init() = 1", "`init` sans `act`"),
        ("ui.fusee(1)", "src/app.ry:2"),
        ("3", "n'est pas une interface"),
        ("write_file(\"/tmp/x\" \"y\")", "erreur"),
    ] {
        write_view(&project, view)?;
        let (ok, said) = ryflow(&project, &["check"])?;
        assert!(!ok && said.contains(expected), "{view} : {said}");
    }
    let (ok, said) = ryflow(Path::new("/"), &["check"])?;
    assert!(!ok && said.contains("ryflow new"), "{said}");
    Ok(())
}

#[test]
fn dev_sert_puis_refait_la_page() -> Outcome {
    let project = project("dev")?;
    let live = |mot: &str| {
        format!("use ryflow/ui\nfn init() = 0\nfn act(etat _action _valeur) = etat + 1\nfn view(_etat) = ui.heading(\"{mot}\")\n")
    };
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ryflow"));
    command.args(["dev", "--port", &port.to_string()]).current_dir(&project).stdout(Stdio::null()).stderr(Stdio::null());
    let mut dev = command.spawn()?;
    let first = wait_for(port, "<h1 tabindex=\"-1\">Bonjour</h1>");
    write_view(&project, "ui.heading(\"Changé\")")?;
    let second = wait_for(port, "<h1 tabindex=\"-1\">Changé</h1>");
    // Le programme qui redessine la page doit être le nouveau, lui aussi, et passer son état au suivant.
    let program = || {
        let page = ask(port).unwrap_or_default();
        let address = page.split_once("data-src=\"").and_then(|(_, rest)| rest.split_once('"')).map_or("", |(a, _)| a);
        send(port, &format!("GET /{address} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")).unwrap_or_default()
    };
    let mut fresh = Vec::new();
    for mot in ["Un", "Deux"] {
        fs::write(project.join("src/app.ry"), live(mot))?;
        fresh.push(wait_for(port, &format!("<h1 tabindex=\"-1\">{mot}</h1>")) && program().contains(&format!("\"{mot}\"")));
    }
    let hands_over = program().matches("ryflow:dev").count() == 2;
    Command::new("kill").arg(dev.id().to_string()).status()?;
    let ended = dev.wait()?;
    assert!(first, "la première page");
    assert!(second, "la page refaite");
    assert_eq!(fresh, [true, true], "le programme refait");
    assert!(hands_over, "l'état passe à l'application refaite");
    assert!(ended.success() && TcpStream::connect(("127.0.0.1", port)).is_err(), "tout est arrêté");
    let (ok, said) = ryflow(&project, &["build"])?;
    assert!(ok && !fs::read_to_string(project.join("build/web/_ryflow/app.ry"))?.contains("ryflow:dev"), "{said}");
    Ok(())
}

/// Un changement fait pendant que l'application se construit se voit aussi.
#[test]
fn dev_ne_perd_pas_un_changement_du_demarrage() -> Outcome {
    let project = project("tot")?;
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ryflow"));
    command.args(["dev", "--port", &port.to_string()]).current_dir(&project).stdout(Stdio::null()).stderr(Stdio::null());
    let mut dev = command.spawn()?;
    // La page construite est écrite, et rien ne la sert encore.
    let built = (0..400).any(|_| {
        std::thread::sleep(Duration::from_millis(25));
        project.join("build/server/app.ry").is_file()
    });
    write_view(&project, "ui.heading(\"Pendant\")")?;
    let seen = wait_for(port, "<h1 tabindex=\"-1\">Pendant</h1>");
    Command::new("kill").arg(dev.id().to_string()).status()?;
    dev.wait()?;
    assert!(built && seen, "construite : {built}, vue : {seen}");
    Ok(())
}

fn wait_for(port: u16, expected: &str) -> bool {
    (0..200).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        ask(port).is_ok_and(|page| page.contains(expected))
    })
}

/// La page, lue jusqu'à la fin.
fn ask(port: u16) -> std::io::Result<String> {
    send(port, "GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
}

fn send(port: u16, request: &str) -> std::io::Result<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    // Large : une machine chargée peut se taire un moment au milieu d'une page.
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.write_all(request.as_bytes())?;
    let mut page = Vec::new();
    let mut part = [0; 4096];
    while !is_whole(&page) {
        match stream.read(&mut part)? {
            0 => break,
            n => page.extend_from_slice(&part[..n]),
        }
    }
    Ok(String::from_utf8_lossy(&page).into_owned())
}

/// La réponse a-t-elle tout le contenu qu'elle annonce ?
fn is_whole(page: &[u8]) -> bool {
    let Some(end) = page.windows(4).position(|w| w == b"\r\n\r\n") else { return false };
    let head = String::from_utf8_lossy(&page[..end]).to_ascii_lowercase();
    let length = head.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse::<usize>().ok());
    length.is_some_and(|n| page.len() >= end + 4 + n)
}

#[test]
fn init_complete_sans_ecraser_et_clean_n_efface_que_build() -> Outcome {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("Complet");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("src"))?;
    write_view(&folder, "ui.heading(\"À moi\")")?;
    let mine = fs::read_to_string(folder.join("src/app.ry"))?;
    let (ok, said) = ryflow(&folder, &["init"])?;
    assert!(ok && said.contains("+ project.ryflow") && !said.contains("+ src/app.ry"), "{said}");
    assert_eq!(fs::read_to_string(folder.join("src/app.ry"))?, mine);
    let (ok, said) = ryflow(&folder, &["init"])?;
    assert!(ok && !said.contains('+'), "{said}");
    assert!(ryflow(&folder, &["build"])?.0 && folder.join("build/web/index.html").is_file());
    assert!(ryflow(&folder, &["clean"])?.0 && !folder.join("build").exists());
    assert_eq!(fs::read_to_string(folder.join("src/app.ry"))?, mine);
    Ok(())
}

#[test]
fn lint_conseille() -> Outcome {
    let project = project("lint")?;
    fs::remove_file(project.join("tests/app_test.ry"))?;
    let (ok, said) = ryflow(&project, &["lint"])?;
    assert!(ok && said.contains("0 conseil"), "{said}");
    write_view(&project, "ui.column({} [ui.button(\"Aller\")])")?;
    fs::write(project.join("src/ryflow/ui.ry"), format!("{}\n", fs::read_to_string(project.join("src/ryflow/ui.ry"))?))?;
    let (ok, said) = ryflow(&project, &["lint"])?;
    assert!(ok && said.contains("UI101") && said.contains("UI102") && said.contains("3 conseil"), "{said}");
    write_view(&project, "ui.button(\"Aller\") |> ui.on_press(\"aller\")")?;
    assert!(ryflow(&project, &["lint"])?.1.contains("rien ne les reçoit"));
    fs::write(project.join("src/autre.ry"), "fn x( = 1\n")?;
    let (ok, said) = ryflow(&project, &["lint"])?;
    assert!(!ok && said.contains("src/autre.ry:1"), "{said}");
    Ok(())
}

/// L'écran écrit d'avance en Rust et celui du navigateur, en RYTHME, sont le même.
#[test]
fn le_navigateur_redessine_la_meme_page() -> Outcome {
    let project = project("vivant")?;
    fs::create_dir_all(project.join("src/outils"))?;
    fs::write(
        project.join("src/outils/mots.ry"),
        "fn grand(x) = upper(x) + _fin\n_fin = \"!\"\ntype Taille = Petit | Grand(n)\n\nfn h(x) = match Grand(x)\n  Grand(n) -> n\n  Petit -> 0\nend\n",
    )?;
    fs::write(
        project.join("src/app.ry"),
        r#"use ryflow/ui
use outils/mots as m
use outils/mots
fn init() = {n: 2.5 mot: "l'été <b> & \"x\""}
fn act(etat action valeur) = match action
  "plus" -> {..etat n: etat.n + valeur}
  _ -> etat
end
fn h(x) = "h local"
fn view(etat) = ui.column({gap: etat.n align: "center"} [
  ui.paragraph("avant") ui.heading(m.grand(etat.mot)) ui.heading(h(1)) ui.paragraph("{mots.h(titre)}")
  ui.glass_card({material: "solid" blur: 3 opacity: 0.25 radius: 4 padding: 5 reflection: true refraction: false dynamic_light: true shadow: "deep" noise: "strong"} [
    ui.row({} [ui.field("A") ui.field("B" etat.mot) |> ui.on_submit("plus" 1) ui.field("C" "") |> ui.named("c")])
    ui.toggle("T" true) |> ui.on_change("autre" 1) ui.toggle("F" false)
  ])
  ui.image("assets/a.png" "") ui.link("Site" "https://exemple.fr/?a=1&b=2") ui.button("+" "quiet") |> ui.on_press("plus" 1) |> ui.named("plus")
])
titre = 7
"#,
    )?;
    same_page(&project)
}

#[test]
fn plusieurs_ecrans_redessinent_la_meme_page() -> Outcome {
    let project = project("ecrans")?;
    fs::write(
        project.join("src/app.ry"),
        r#"use ryflow/ui
fn init() = {screen: []}
fn act(etat action valeur) = match action
  "ouvrir" -> {..etat screen: ["fiche" valeur]}
end
fn view(etat) = ui.column({} [
  ui.heading("{etat.screen}")
  ui.button("Ouvrir") |> ui.on_press("ouvrir" 3)
  ui.link("Fiche" "/fiche/l%C3%A9a" "quiet") ui.link("Ici" "/") ui.link("Dehors" "https://exemple.fr")
  ui.tab_bar([ui.link("Un" "/") ui.link("Deux" "/deux")])
])
"#,
    )?;
    same_page(&project)?;
    let (_, said) = ryflow(&project, &["check"])?;
    assert!(said.contains("3 écran(s)") && said.contains("3 action(s)"), "{said}");
    Ok(())
}

#[test]
fn les_champs_se_dessinent_pareil() -> Outcome {
    let project = project("champs")?;
    fs::write(
        project.join("src/app.ry"),
        r#"use ryflow/ui
fn init() = {a: "1.5"}
fn act(etat action valeur) = match action
  "a" -> {..etat a: valeur}
end
sortes = ["number" "date" "time" "email" "password" "phone" "url" "search" "long" "code"]
fn view(etat) = ui.column({} [
  ui.heading("Champs")
  ..(sortes |> map(fn(s) = ui.field(s etat.a) |> ui.kind(s) |> ui.on_change("a")))
  ui.field("Sans valeur") |> ui.kind("long") |> ui.hint("Une <aide>") |> ui.named("libre")
  ui.field("Faux" "x") |> ui.hint("cachée") |> ui.error("Il manque l'arobase") |> ui.on_submit("absente") |> ui.disabled()
  ui.field("Rien" "x") |> ui.hint("") |> ui.error("") |> ui.disabled(false)
  ui.button("Non") |> ui.disabled(true) |> ui.on_press("absente")
  ui.toggle("Non" true) |> ui.disabled()
  ui.choice("Non" ["a" "b"] "a") |> ui.disabled()
  ui.choice("Non" ["a" "b" "c" "d" "e" "f"] "a") |> ui.disabled()
])
"#,
    )?;
    same_page(&project)
}

#[test]
fn la_mise_en_page_se_dessine_pareil() -> Outcome {
    let project = project("mise_en_page")?;
    fs::write(
        project.join("src/app.ry"),
        r##"use ryflow/ui
fn init() = {n: 1}
fn act(etat _action _valeur) = etat
fn view(etat) = ui.column({} [
  ui.badge("Neuf <b>") ui.badge("{etat.n}" "warning")
  ui.slider("Volume" 5.0 0 10) |> ui.on_change("volume") ui.slider("Zoom" 1.5 -1 2) |> ui.step(0.5) |> ui.disabled() ui.progress("Fini" 1.0)
  ui.chart("Semaine <1>" [["Lun" 3] ["Mar" 16.0] ["Mer" 0] ["Jeu" 5.5]]) ui.chart("Rien" [["a" 0]])
  ui.video("https://exemple.fr/a.mp4?a=1&b=2" "La \"mer\"") |> ui.poster("assets/a.webp") |> ui.ratio("16:9") |> ui.named("film") ui.video("assets/a.mp4" "Deux") ui.audio("Vagues <1>" "assets/a.m4a")
  ui.button("Jeter" "quiet") |> ui.icon("trash") |> ui.compact() |> ui.disabled() ui.link("Site" "https://exemple.fr" "main") |> ui.icon("next") |> ui.compact(false) ui.menu("Plus" ["a"]) |> ui.icon("more") |> ui.compact() |> ui.named("reste")
  ui.rich_text(["Un <b> " ui.bold("gras & fort") ", " ui.italic("penché") " " ui.mark("vu") ui.code("a < \"b\"") ui.span("non" "strike") " puis " ui.link("ici" "https://exemple.fr/?a=1&b=2") "."]) |> ui.named("riche") ui.rich_text([])
  ui.glass_card({material: "liquid"} [ui.paragraph("bouge")]) |> ui.animate("rise") |> ui.delay(0.25) |> ui.duration(1) |> ui.trigger("view")
  ui.stack({padding: 8} [ui.paragraph("fond") |> ui.place("fill") ui.badge("coin") |> ui.place("top-end")]) |> ui.max_width(300) |> ui.min_height(120)
  ui.row({} [ui.paragraph("a") |> ui.grow() ui.paragraph("b") |> ui.grow(false)])
  ui.badge("deux") |> ui.animate("pulse") ui.list(ui.stagger([ui.paragraph("a") ui.paragraph("b")]))
  ui.avatar("  maxime \"de\" lestage ") ui.avatar("Élodie" "data:image/jpeg;base64,/9j/2Q==") ui.avatar("<b> &") |> ui.named("tete") ui.avatar("Léa & co" "https://exemple.fr/a.png?a=1&b=2")
  ui.drawing("Un \"soleil\"" 200 120.5 [ui.disc(100 60.126 -0.0 "#ffaa00") ui.disc(-0.001 1 2) ui.box(0 0 10 1000000 "soft") ui.stroke([[0 0] [1.005 -2.5]]) ui.stroke([[0 0] [9 9]] "danger" 0.333) ui.polygon([[0 0] [5 0] [2.5 4]] "success") ui.curve([[0 0] [10 7.5] [20 -3]] "soft" 1.5) ui.curve([[1 1] [2 2]]) ui.blob([[0 0] [10.1 0] [7 9] [1 5]] ui.fade("accent" "#00ff7f" "right")) ui.disc(3 3 2 ui.fade("text" "danger"))]) ui.drawing("Rien" 1 1 [])
  ui.table("Notes <1>" [["Nom" "Point" "&"] ["Léa <b>" 12.0 "x"] ["Tom" -0.5 "\"y\""] [3 1000000 ""]]) ui.table("Vide" [["Seule"]]) |> ui.named("vide")
  ui.collection("Recettes <1>" [["a" "Tarte & <b>" "45 \"min\"" "data:image/jpeg;base64,/9j/2Q=="] ["b" "Soupe"] "Pain" ["Eau"]]) |> ui.on_change("plus") |> ui.named("recettes") ui.collection("Rien à toucher" [["a" "Un" "deux"]]) ui.collection("Vide" [])
  ui.menu("Plus <1>" ["Copier" ["non" "Jeter \"tout\""]] "quiet") |> ui.on_change("plus") ui.menu("Rien" ["a"]) |> ui.named("rien") |> ui.disabled()
  ui.grid({min: 120 gap: 8} [ui.glass_card({padding: 8} [ui.heading("Un")]) ui.paragraph("Deux")])
  ui.scroll("Photos \"d'été\"" [ui.image("https://exemple.fr/a.png" "La mer") |> ui.ratio("3:4") ui.button("Suite") |> ui.on_press("suite") |> ui.named("suite")])
])
"##,
    )?;
    same_page(&project)?;
    let html = fs::read_to_string(project.join("build/web/index.html"))?;
    assert!(html.contains("data-tone=\"warning\"") && html.contains("data-ratio=\"3:4\""), "{html}");
    assert!(html.contains("role=\"group\" aria-label=\"Photos &quot;d&#39;été&quot;\" tabindex=\"0\""), "{html}");
    Ok(())
}

#[test]
fn les_choix_et_les_fenetres_se_dessinent_pareil() -> Outcome {
    let project = project("fenetre")?;
    fs::write(
        project.join("src/app.ry"),
        r#"use ryflow/ui
fn init() = {screen: [] langue: "en" ouverte: true}
fn act(etat action valeur) = match action
  "langue" -> {..etat langue: valeur}
  "fermer" -> {..etat ouverte: false}
end
fn view(etat) = ui.column({gap: 9} [
  ui.nav_bar("Choix & <co>" [ui.link("Retour" "/") |> ui.icon("back") ui.button("Ok") |> ui.on_press("fermer") |> ui.icon("check") |> ui.compact() ui.menu("Plus" ["a"]) |> ui.on_change("langue")]) |> ui.named("barre")
  ui.refresh("Actualiser \"tout\"" etat.ouverte) |> ui.on_press("fermer")
  ui.popover("Aide <?>" [ui.heading("Bonjour") ui.field("Dedans") ui.button("Oui") |> ui.on_press("fermer")]) |> ui.icon("info") |> ui.compact() ui.popover("Autre" [ui.paragraph("a")]) |> ui.named("autre") |> ui.disabled()
  ui.heading("Choix")
  ui.field("Nom <b>" "\"x\" > y") |> ui.on_submit("fermer")
  ui.choice("Langue" [["fr" "Français"] ["en" "l'<English>"]] etat.langue) |> ui.on_change("langue") |> ui.named("langue")
  ui.choice("Sans réponse" ["a" "b" "c" "d" "e" "f"] "")
  ui.choice("Menu" ["a" "b" "c" "d" "e" "f"] "c") |> ui.on_change("langue")
  ui.progress("Fait" 0.25) ui.progress("Attente")
  ui.list([ui.paragraph("un") ui.toggle("deux" true) ui.swipe(ui.paragraph("a & b") [ui.button("Jeter <b>") |> ui.on_press("fermer") |> ui.icon("trash") ui.button("Lu")]) |> ui.named("ligne")])
  ui.field("Code" "") |> ui.kind("otp") ui.field("Qui" "") |> ui.kind("name") ui.more("La \"suite\"" true) |> ui.on_press("fermer") ui.more("Fin") |> ui.on_press("fermer") ui.toast("C'est <fait>" "success") |> ui.on_close("fermer")
  ..(if etat.ouverte then [ui.dialog("Fermer ?" [ui.paragraph("Vraiment") ui.choice("Oui ?" ["oui" "non"] "non") ui.button("Fermer") |> ui.on_press("fermer")]) |> ui.on_close("fermer")] else [])
  ui.tab_bar([ui.link("Un" "/")])
])
"#,
    )?;
    same_page(&project)?;
    let html = fs::read_to_string(project.join("build/web/index.html"))?;
    // Tout ce que couvre la fenêtre est hors d'atteinte, et rien d'autre.
    assert_eq!(html.matches(" inert>").count(), 18, "{html}");
    let (ok, said) = ryflow(&project, &["lint"])?;
    assert!(ok && !said.contains("UI105"), "{said}");
    Ok(())
}

/// La page écrite par RYFLOW et celle que FACILE calcule avec l'îlot.
fn same_page(project: &Path) -> Outcome {
    for words in [&["check"][..], &["build"]] {
        let (ok, said) = ryflow(project, words)?;
        assert!(ok, "{said}");
    }
    let inside = |html: &str| {
        let island = html.split_once("<facile-island").and_then(|(_, rest)| rest.split_once("</facile-island>"));
        island.and_then(|(island, _)| island.split_once('>')).map(|(_, inside)| inside.to_string())
    };
    let written = inside(&fs::read_to_string(project.join("build/web/index.html"))?).ok_or("pas d'îlot")?;
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let mut facile = Command::new("facile")
        .args(["serve", "build/live"])
        .current_dir(project)
        .env("PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let served = wait_for(port, "</facile-island>").then(|| ask(port)).transpose();
    facile.kill()?;
    facile.wait()?;
    assert_eq!(served?.as_deref().and_then(inside), Some(written));
    Ok(())
}

#[test]
fn la_visite_trouve_les_ecrans_casses() -> Outcome {
    let project = project("visite")?;
    fs::remove_file(project.join("tests/app_test.ry"))?;
    let app = |view: &str, screen: &str| {
        format!(
            "use ryflow/ui\nfn init() = {{screen: {screen}}}\nfn act(etat action valeur) = etat\nfn _page(liens) = ui.column({{}} liens)\nfn view(etat) = match etat.screen\n{view}\nend\n"
        )
    };
    let link = |to: &str| format!("  [] -> _page([ui.link(\"a\" \"{to}\")])");
    for (code, expected) in [
        (app(&format!("{}\n  _ -> _page([ui.button(\"\")])", link("/")), "[]"), "à une adresse inconnue"),
        (app(&link("/"), "[]"), "à une adresse inconnue"),
        (app(&format!("{}\n  [\"un\" x] -> ui.heading(1 / 0)\n  _ -> _page([])", link("/un/b%20c")), "[]"), "à l'adresse /un/b%20c"),
        (app(&format!("{}\n  _ -> _page([])", link("/")), "[\"un\"]"), "elle vaut `[]`"),
        (app(&format!("{}\n  _ -> _page([])\nend\nfn keep(etat) = match etat\n  _ -> etat", link("/")), "[]"), "il ne se garde pas"),
    ] {
        fs::write(project.join("src/app.ry"), &code)?;
        let (ok, said) = ryflow(&project, &["check"])?;
        assert!(!ok && said.contains(expected), "{expected} :\n{code}\n{said}");
    }
    Ok(())
}

#[test]
fn une_action_oubliee_se_voit_au_controle() -> Outcome {
    let project = project("oubli")?;
    let path = project.join("src/app.ry");
    let app = fs::read_to_string(&path)?;
    fs::write(&path, app.replace("on_press(\"toucher\")", "on_press(\"touchr\")"))?;
    let (ok, said) = ryflow(&project, &["check"])?;
    assert!(!ok && said.contains("action inconnue : touchr"), "{said}");
    fs::write(
        &path,
        app.replace("prenom: valeur}", "prenom: valeur touches: ()}")
            .replace("ui.button(\"Touché {etat.touches} fois\")", "ui.button(if etat.touches == () then \"\" else \"ok\")"),
    )?;
    let (ok, said) = ryflow(&project, &["check"])?;
    assert!(!ok && said.contains("après l'action `ecrire`") && said.contains("UI004"), "{said}");
    Ok(())
}

#[test]
fn keep_se_verifie() -> Outcome {
    let project = project("garder")?;
    let path = project.join("src/app.ry");
    let app = fs::read_to_string(&path)?;
    for (kept, expected) in [
        ("{prenon: 1}", "le champ `prenon`"),
        ("etat.prenom", "rend les champs à garder"),
        ("{prenom: :lu}", "ne revient pas telle quelle"),
    ] {
        let wrong = app.replace("{prenom: etat.prenom notifications: etat.notifications}", kept);
        assert_ne!(wrong, app);
        fs::write(&path, wrong)?;
        let (ok, said) = ryflow(&project, &["check"])?;
        assert!(!ok && said.contains(expected), "{kept} : {said}");
    }
    fs::write(&path, "use ryflow/ui\nfn keep(etat) = {}\nfn view() = ui.heading(\"a\")\n")?;
    assert!(ryflow(&project, &["check"])?.1.contains("sans état à garder"));
    Ok(())
}

/// Les exemples du dépôt gardent la bibliothèque de cette version.
#[test]
fn les_exemples_sont_a_jour() -> Outcome {
    for name in ["taches", "messages", "comptes", "atelier", "verre", "appareil", "apercu"] {
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../exemples").join(name);
        for words in [&["lint"][..], &["check"], &["test"]] {
            let (ok, said) = ryflow(&example, words)?;
            // L'aperçu du Studio n'a pas de titre à lui : son seul conseil le dit.
            let expected = if name == "apercu" { "1 conseil" } else { "0 conseil" };
            assert!(ok && (words[0] != "lint" || said.contains(expected)), "{name} : {said}");
        }
    }
    // Le même moteur d'essai, dans l'atelier et dans le Studio du site.
    let shared =
        |name: &str| fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../exemples").join(name).join("src/essai.ry"));
    assert_eq!(shared("atelier")?, shared("apercu")?);
    Ok(())
}

/// Une application qui demande `to` au serveur, et montre la réponse.
fn write_asking(project: &Path, ask: &str) -> Outcome {
    let app = format!(
        "use ryflow/ui\nuse ryflow/net\nfn init() = {{mot: \"rien\"}}\nfn act(etat action valeur) = match action\n  \"lire\" -> net.with(etat [{ask}])\n  \"recu\" -> match valeur\n    Ok(mot) -> {{mot: mot}}\n    Err(raison) -> {{mot: raison}}\n  end\nend\nfn view(etat) = ui.column({{}} [ui.heading(etat.mot) ui.button(\"Lire\") |> ui.on_press(\"lire\")])\n"
    );
    Ok(fs::write(project.join("src/app.ry"), app)?)
}

#[test]
fn les_demandes_se_verifient() -> Outcome {
    let project = project("demandes")?;
    fs::create_dir_all(project.join("assets"))?;
    fs::write(project.join("assets/mot.json"), "\"bon\"")?;
    fs::write(project.join("assets/faux.json"), "[1]")?;
    let external = "net.load(\"https://api.exemple.fr/mot\" \"recu\")";
    for (ask, expected) in [
        ("net.load(\"assets/mot.json\" \"recu\")", ""),
        ("net.load(\"/api/mot\" \"recu\")", ""),
        ("net.submit(\"post\" \"/api/mot\" {a: 1} \"recu\")", ""),
        ("net.load(\"assets/faux.json\" \"recu\")", "après la réponse `recu`, avec le fichier"),
        ("net.load(\"assets/absent.json\" \"recu\")", "absent.json"),
        ("net.load(\"/api/mot\" \"oubli\")", "après la réponse `oubli`, sans réponse du serveur"),
        ("net.load(\"http://exemple.fr\" \"recu\")", "n'est pas une adresse"),
        ("net.load(\"/api/mot\" \"pas un nom\")", "ne peut pas nommer une action"),
        ("net.submit(\"get\" \"/api/mot\" () \"recu\")", ""),
        ("net.submit(\"trace\" \"/api/mot\" () \"recu\")", "ne connaît pas « trace »"),
        ("12", "une demande illisible"),
        (external, "api.exemple.fr n'est pas déclaré"),
    ] {
        write_asking(&project, ask)?;
        let (ok, said) = ryflow(&project, &["check"])?;
        assert!(ok == expected.is_empty() && said.contains(expected), "{ask} : {said}");
    }
    write_asking(&project, external)?;
    let manifest = project.join("project.ryflow");
    let text = fs::read_to_string(&manifest)?;
    let declared = text.replace("servers = []", "servers = [\"api.exemple.fr\"]");
    assert_ne!(declared, text);
    fs::write(&manifest, declared)?;
    let (ok, said) = ryflow(&project, &["check"])?;
    assert!(ok, "{said}");
    let (ok, said) = ryflow(&project, &["build"])?;
    assert!(ok && fs::read_to_string(project.join("build/web/_ryflow/app.ry"))?.contains("_serveurs = [\"api.exemple.fr\"]"), "{said}");
    Ok(())
}

/// `ryflow dev` lance l'application et son serveur, et le relance quand son code change.
#[test]
fn dev_lance_aussi_le_serveur() -> Outcome {
    let project = project("serveur")?;
    let api = project.join("server/api.ry");
    let code = |mot: &str| format!("fn routes(serveur) = serveur |> on_any(\"/api/mot\" fn(req) = json(\"{mot}\"))\n");
    fs::create_dir_all(project.join("server"))?;
    fs::write(&api, code("premier"))?;
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ryflow"));
    command.args(["dev", "--port", &port.to_string()]).current_dir(&project).stdout(Stdio::null()).stderr(Stdio::null());
    let mut dev = command.spawn()?;
    let request = |origin: &str| {
        format!("POST /api/mot HTTP/1.1\r\nHost: localhost\r\nOrigin: {origin}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
    };
    let until = |expected: &str| {
        (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            send(port, &request("http://localhost")).is_ok_and(|r| r.contains(expected))
        })
    };
    let first = until("premier");
    let foreign = send(port, &request("https://ailleurs.exemple"))?;
    let page = ask(port)?;
    let reload = page.contains("_ryflow/dev.js") && page.contains("camera=(), microphone=(), geolocation=()");
    fs::write(&api, "fn routes(serveur = serveur\n")?;
    std::thread::sleep(Duration::from_millis(1500));
    let still = until("premier");
    fs::write(&api, code("second"))?;
    let second = until("second");
    Command::new("kill").arg(dev.id().to_string()).status()?;
    let ended = dev.wait()?;
    assert!(first && second && still, "le serveur : {first} {second} {still}");
    assert!(foreign.starts_with("HTTP/1.1 403"), "{foreign}");
    assert!(reload, "la page se recharge : {page}");
    assert!(ended.success(), "tout s'arrête : {ended}");
    let (ok, said) = ryflow(&project, &["build"])?;
    assert!(ok && !fs::read_to_string(project.join("build/server/app.ry"))?.contains("_ryflow_dev"), "{said}");
    assert!(!project.join("build/server/web/_ryflow/dev.js").exists());
    Ok(())
}

fn add_to_manifest(project: &Path, text: &str) -> Outcome {
    let path = project.join("project.ryflow");
    let before = fs::read_to_string(&path)?.replace("[dependencies]\n", "");
    Ok(fs::write(&path, format!("{before}\n{text}\n"))?)
}

/// L'état peut choisir les couleurs ; la page écrite et la page redessinée le disent pareil.
#[test]
fn l_application_choisit_ses_couleurs() -> Outcome {
    let project = project("couleurs")?;
    let app = |theme: &str| {
        format!(
            "use ryflow/ui\nfn init() = {{theme: {theme}}}\nfn act(etat action valeur) = {{theme: valeur}}\nfn view(etat) = ui.column({{gap: 8}} [ui.heading(\"a\") ui.button(\"b\") |> ui.on_press(\"c\" \"light\")])\n"
        )
    };
    let path = project.join("src/app.ry");
    fs::write(&path, app("\"dark\""))?;
    add_to_manifest(&project, "[theme]\nradius = 8\n[theme.light]\naccent = \"#7a1fa2\"")?;
    same_page(&project)?;
    let page = fs::read_to_string(project.join("build/web/index.html"))?;
    assert!(page.contains("data-mode=\"dark\"") && page.contains("--coin:8;") && page.contains("--accent:#7a1fa2"));
    fs::write(&path, app("\"system\""))?;
    same_page(&project)?;
    assert!(!fs::read_to_string(project.join("build/web/index.html"))?.contains("data-mode=\"system\""));
    fs::write(&path, app("\"contrast\""))?;
    same_page(&project)?;
    let page = fs::read_to_string(project.join("build/web/index.html"))?;
    // Le violet de l'application se lit très bien sur du blanc : il reste ; pas sur du noir.
    assert!(page.contains("data-mode=\"contrast\""));
    assert!(page.contains(":root:has([data-mode=contrast]){--fond:#ffffff;--encre:#000000;--doux:#000000;"));
    let sharp = page.split(":root:has([data-mode=contrast]){").nth(1).unwrap_or_default();
    assert!(sharp.split('}').next().is_some_and(|css| css.contains("--accent:#7a1fa2;--sur-accent:#ffffff")));
    fs::write(&path, app("\"bleu\""))?;
    let (ok, said) = ryflow(&project, &["build"])?;
    assert!(!ok && said.contains("`theme`"), "{said}");
    Ok(())
}

/// Une couleur choisie parmi celles du projet ; la page écrite et la page redessinée la disent pareil.
#[test]
fn l_application_choisit_sa_couleur() -> Outcome {
    let project = project("accents")?;
    let app = |accent: &str| {
        format!(
            "use ryflow/ui\nfn init() = {{theme: \"dark\" accent: \"{accent}\"}}\nfn act(etat _action valeur) = {{..etat accent: valeur}}\nfn view(etat) = ui.column({{gap: 8}} [ui.heading(\"a\") ui.button(\"b\") |> ui.on_press(\"c\" \"prune\")])\n"
        )
    };
    let path = project.join("src/app.ry");
    // Sans couleurs dans le projet, un champ `accent` ne veut rien dire de particulier.
    fs::write(&path, app("bleu"))?;
    let (ok, said) = ryflow(&project, &["build"])?;
    assert!(ok, "{said}");
    add_to_manifest(&project, "[theme.accents]\nprune = \"#7a1fa2\"")?;
    let (ok, said) = ryflow(&project, &["build"])?;
    assert!(!ok && said.contains("`accent`") && said.contains("prune"), "{said}");
    fs::write(&path, app("prune"))?;
    same_page(&project)?;
    let page = fs::read_to_string(project.join("build/web/index.html"))?;
    assert!(page.contains("data-mode=\"dark\" data-accent=\"prune\""));
    assert!(page.contains(":root:has([data-accent=prune]){--accent:#7a1fa2;--sur-accent:#ffffff}"));
    fs::write(&path, app(""))?;
    same_page(&project)?;
    assert!(!fs::read_to_string(project.join("build/web/index.html"))?.contains("data-accent=\""));
    Ok(())
}

/// Le verre n'est jamais obligatoire : ni pour le projet, ni pour la personne.
#[test]
fn le_verre_se_refuse() -> Outcome {
    let project = project("sans-verre")?;
    let app = |glass: &str| {
        format!(
            "use ryflow/ui\nfn init() = {{n: 0{glass}}}\nfn act(etat _action valeur) = {{..etat n: valeur}}\nfn view(etat) = ui.glass_card({{material: \"liquid\"}} [ui.heading(\"{{etat.n}}\") ui.button(\"b\") |> ui.on_press(\"c\" 1)])\n"
        )
    };
    let read = || fs::read_to_string(project.join("build/web/index.html"));
    let path = project.join("src/app.ry");
    let bends = project.join("build/web/_ryflow/verre.js");
    add_to_manifest(&project, "[theme]\nbackdrop = \"color\"\nglass = false")?;
    // Le projet n'en veut pas : rien n'est envoyé pour le dessiner.
    fs::write(&path, app(""))?;
    same_page(&project)?;
    assert!(read()?.contains(" data-glass=\"false\">\n<head>") && !bends.exists());
    // La personne choisit : son choix passe avant.
    fs::write(&path, app(" glass: true"))?;
    same_page(&project)?;
    assert!(!read()?.contains("data-glass=\"false\"") && bends.exists());
    fs::write(&path, app(" glass: false"))?;
    same_page(&project)?;
    assert_eq!(read()?.matches("data-glass=\"false\"").count(), 1);
    fs::write(&path, app(" glass: \"non\""))?;
    let (ok, said) = ryflow(&project, &["build"])?;
    assert!(!ok && said.contains("`glass`"), "{said}");
    Ok(())
}

/// La taille, les espaces, la matière et l'ombre du projet, pour ce qui n'en dit rien.
#[test]
fn le_theme_regle_tout() -> Outcome {
    let project = project("reglages")?;
    let path = project.join("src/app.ry");
    fs::write(
        &path,
        "use ryflow/ui\nfn init() = 0\nfn act(etat _action _valeur) = etat + 1\nfn view(etat) = ui.column({gap: 8} [ui.heading(\"{etat}\") ui.glass_card({} [ui.button(\"b\") |> ui.on_press(\"c\")]) ui.glass_card({material: \"clear\" shadow: \"soft\"} [ui.paragraph(\"d\")])])\n",
    )?;
    let read = || fs::read_to_string(project.join("build/web/index.html"));
    let bends = project.join("build/web/_ryflow/verre.js");
    same_page(&project)?;
    assert!(read()?.contains("--air:1;") && !read()?.contains(":not([data-material]))") && !bends.exists());
    add_to_manifest(&project, "[theme]\nbackdrop = \"color\"\ntext = 110\nspacing = 125\nmaterial = \"liquid\"\nshadow = \"deep\"")?;
    same_page(&project)?;
    let page = read()?;
    assert!(page.contains("--air:1.25;") && page.contains(";font-size:110%}"));
    assert!(page.contains(".r-glass:is([data-material=liquid],:not([data-material])){--blur:6;"));
    assert!(page.contains(".r-glass:is([data-shadow=deep],:not([data-shadow])){--ombre:"));
    assert!(bends.exists());
    // Chaque matière du thème est une matière de `ui.glass_card`.
    for name in ["clear", "frosted", "ultra", "liquid", "dynamic", "vibrant", "adaptive", "solid"] {
        let text = fs::read_to_string(project.join("project.ryflow"))?.replace("material = \"liquid\"", &format!("material = \"{name}\""));
        let manifest = ryflow_core::Manifest::parse(&text, Path::new("project.ryflow"))?;
        assert_eq!(manifest.theme.material.map(|m| m.name()), Some(name));
        let card = format!("{{\"kind\":\"glass_card\",\"props\":{{\"material\":\"{name}\"}}}}");
        assert!(ryflow_ui_ir::Document::from_json(&card).is_ok() && page.contains(&format!("[data-material={name}]")), "{name}");
    }
    Ok(())
}

/// Le programme envoyé ne contient que ce dont l'application se sert, et reste entier.
#[test]
fn le_programme_est_leger() -> Outcome {
    let project = project("leger")?;
    let path = project.join("src/app.ry");
    let read = || fs::read_to_string(project.join("build/web/_ryflow/app.ry"));
    let app = |uses: &str, body: &str| {
        format!(
            "use ryflow/ui\n{uses}fn init() = 0\nfn act(etat _action _valeur) = etat + 1\nfn view(etat) = ui.column({{gap: 8}} [ui.heading(\"{{etat}}\") ui.button(\"b\") |> ui.on_press(\"c\") {body}])\n"
        )
    };
    fs::write(&path, app("", ""))?;
    same_page(&project)?;
    let small = read()?;
    for gone in ["fn _barres(", "fn chart(", "\"r-slider\"", "\"dialog\" ->"] {
        assert!(!small.contains(gone), "{gone}");
    }
    fs::write(&path, app("", "ui.chart(\"d\" [[\"e\" 2]])"))?;
    same_page(&project)?;
    assert!(read()?.contains("fn _barres(") && !read()?.contains("\"r-slider\""));
    // Dans le doute, tout reste : un composant écrit à la main, des données venues d'ailleurs.
    let load = "use ryflow/net\nfn relire() = net.load(\"/api/a\" \"c\")\n";
    for (uses, body) in [("", "{kind: \"badge\" props: {text: \"f\"}}"), (load, "")] {
        fs::write(&path, app(uses, body))?;
        same_page(&project)?;
        assert!(read()?.contains("\"r-slider\"") && read()?.contains("fn _barres("), "{body}");
    }
    // Chaque composant, seul, garde tout ce qui le dessine.
    let folder = project.join("build/seuls");
    fs::create_dir_all(&folder)?;
    for kind in ryflow_ui_ir::Kind::ALL {
        let name = kind.spec().name;
        let code = ryflow_rythme::reachable(&ryflow_render_web::live(Some(&[name].into())), &ryflow_render_web::LIVE_ENTRIES);
        assert!(name == "toggle" || code.contains(&format!("    \"{name}\" ->")), "{name}");
        fs::write(folder.join(format!("{name}.ry")), format!("fn h(_nom _attributs = () _enfants = ()) = ()\n{code}"))?;
    }
    let checked = Command::new("rythme").arg("check").arg(&folder).output()?;
    assert!(checked.status.success(), "{}", String::from_utf8_lossy(&checked.stdout));
    Ok(())
}

/// Les projets natifs s'écrivent partout ; seuls leurs outils manquent parfois.
#[test]
fn les_projets_natifs() -> Outcome {
    let project = project("natif")?;
    let manifest = project.join("project.ryflow");
    // Une application neuve vise les deux ; ici, on les retire d'abord.
    let new = fs::read_to_string(&manifest)?;
    assert!(new.contains("ios = true") && new.contains("android = true"));
    let before = new.replace("ios = true", "ios = false").replace("android = true", "android = false");
    fs::write(&manifest, &before)?;
    // Sans les outils de la machine : seule l'écriture se vérifie ici.
    let build = |target: &str| -> Result<(bool, String), Box<dyn Error>> {
        let path = std::env::var("PATH")?;
        let folders = std::env::split_paths(&path).filter(|p| !p.join("gradle").exists() && !p.join("xcodebuild").exists());
        let done = Command::new(env!("CARGO_BIN_EXE_ryflow"))
            .args(["build", "--target", target])
            .current_dir(&project)
            .env("PATH", std::env::join_paths(folders)?)
            .output()?;
        Ok((done.status.success(), format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr))))
    };
    assert!(build("android")?.1.contains("android = true"));
    assert!(!build("windows")?.0);
    fs::write(
        &manifest,
        before
            .replace("name = \"Carnet\"", "name = \"L'été & <moi>\"\nsite = \"https://exemple.fr/ete/\"")
            .replace("ios = false", "ios = true")
            .replace("android = false", "android = true")
            .replace("location = false", "location = true"),
    )?;
    fs::write(
        project.join("src/app.ry"),
        "use ryflow/ui\nuse ryflow/net\nuse ryflow/device\nfn init() = 0\nfn act(etat action _valeur) = if action == \"a\" then net.with(etat [device.locate(\"b\") net.load(\"/api/a\" \"b\")]) else etat\nfn view(_etat) = ui.button(\"a\") |> ui.on_press(\"a\")\n",
    )?;
    for target in ["android", "ios"] {
        let (ok, said) = build(target)?;
        assert!(ok, "{said}");
    }
    let read = |path: &str| fs::read_to_string(project.join("build").join(path));
    let android = read("android/app/src/main/AndroidManifest.xml")?;
    assert!(
        android.contains("ACCESS_FINE_LOCATION") && !android.contains("RECORD_AUDIO") && android.contains("android:host=\"exemple.fr\"")
    );
    assert!(read("android/app/src/main/res/values/valeurs.xml")?.contains(">L\\'été &amp; &lt;moi&gt;<"));
    let ios = read("ios/Info.plist")?;
    assert!(ios.contains("NSLocationWhenInUse") && !ios.contains("NSCamera") && ios.contains("<string>L'été &amp; &lt;moi&gt;</string>"));
    for web in ["android/app/src/main/assets/web", "ios/Application/web"] {
        let script = read(&format!("{web}/_ryflow/facile.js"))?;
        assert!(script.contains("? ryflowServeur : fetch") && script.contains("async function ryflowHote("), "{web}");
        assert!(!project.join("build").join(web).join("sw.js").exists());
    }
    assert!(!project.join("build/web").exists(), "la version Web n'est pas touchée");
    // Un serveur sans adresse : l'application ne saurait pas où le joindre.
    fs::create_dir_all(project.join("server"))?;
    fs::write(project.join("server/api.ry"), "fn routes(serveur) = serveur\n")?;
    fs::write(&manifest, fs::read_to_string(&manifest)?.replace("site = \"https://exemple.fr/ete/\"\n", ""))?;
    let (ok, said) = build("ios")?;
    assert!(!ok && said.contains("site = "), "{said}");
    Ok(())
}

/// Chaque modèle donne un projet entier, sans erreur ni conseil, dont les tests passent.
#[test]
fn chaque_modele_est_entier() -> Outcome {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("modeles");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder)?;
    let (_, list) = ryflow(&folder, &["templates"])?;
    let names: Vec<&str> = list.lines().filter_map(|l| l.split_whitespace().next()).collect();
    assert!(names.len() >= 10, "{list}");
    std::thread::scope(|scope| {
        let work = |some: &[&str]| {
            for name in some {
                assert!(ryflow(&folder, &["new", name, "--template", name]).is_ok_and(|(ok, _)| ok), "{name}");
                for word in ["lint", "test", "build"] {
                    let done = ryflow(&folder.join(name), &[word]);
                    assert!(done.as_ref().is_ok_and(|(ok, said)| *ok && !said.contains("conseil :")), "{name} {word} : {done:?}");
                }
            }
        };
        for some in names.chunks(names.len().div_ceil(3)) {
            scope.spawn(move || work(some));
        }
    });
    let (ok, said) = ryflow(&folder, &["new", "Autre", "--template", "inconnu"])?;
    assert!(!ok && said.contains("carnet"), "{said}");
    Ok(())
}

/// Ce qui se livre : vérifié, sans secret, et le même à chaque fois.
#[test]
fn ce_qui_se_livre() -> Outcome {
    let project = project("livrer")?;
    let out = project.join("build/livrables");
    let (ok, said) = ryflow(&project, &["package"])?;
    assert!(ok, "{said}");
    let sums = fs::read_to_string(out.join("EMPREINTES.txt"))?;
    for name in ["-web.zip", "-nomenclature.cdx.json", "-provenance.json"] {
        assert!(sums.contains(name), "{sums}");
    }
    assert!(ryflow(&project, &["package"])?.0 && fs::read_to_string(out.join("EMPREINTES.txt"))? == sums, "le même paquet");
    assert!(ryflow(&project, &["verify", "build/livrables"])?.0);
    fs::write(out.join("ajout.txt"), "a")?;
    assert!(ryflow(&project, &["verify", "build/livrables"])?.1.contains("en trop"));
    assert!(ryflow(&project, &["key", "cle"])?.1.contains("hors du projet"));
    fs::write(project.join(".env"), "CLE=azertyuiop\n")?;
    write_view(&project, "ui.heading(\"azertyuiop\")")?;
    let (ok, said) = ryflow(&project, &["build"])?;
    assert!(!ok && said.contains("la valeur de CLE") && !said.contains("azertyuiop"), "{said}");
    Ok(())
}

/// Une application dessinée sur un téléphone arrive par un lien.
#[test]
fn un_lien_devient_un_projet() -> Outcome {
    // ["Été 2","use ryflow/ui\nuse ryflow/device\n…"], avec `device.locate(` dedans.
    let link = "https://exemple.fr/#/recevoir/WyLDiXTDqSAyIiwidXNlIHJ5Zmxvdy91aVxudXNlIHJ5Zmxvdy9kZXZpY2VcbnVzZSByeWZsb3cvbmV0XG5mbiBpbml0KCkgPSB7bG86ICgpfVxuZm4gYWN0KGV0YXQgYWN0aW9uIHZhbGV1cikgPSBpZiBhY3Rpb24gPT0gXCJvdVwiIHRoZW4gbmV0LndpdGgoZXRhdCBbZGV2aWNlLmxvY2F0ZShcImljaVwiKV0pIGVsc2Ugey4uZXRhdCBsbzogdmFsZXVyfVxuZm4gdmlldyhfZXRhdCkgPSB1aS5idXR0b24oXCJPw7kgP1wiKSB8PiB1aS5vbl9wcmVzcyhcIm91XCIpXG4iXQ";
    let folder = std::env::temp_dir().join(format!("ryflow-lien-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder)?;
    let (ok, said) = ryflow(&folder, &["receive", link, "--id", "fr.exemple.ete", "--version", "1.2.0"])?;
    assert!(ok, "{said}");
    let project = folder.join("Ete2");
    let manifest = fs::read_to_string(project.join("project.ryflow"))?;
    for expected in ["\"Été 2\"", "fr.exemple.ete", "1.2.0", "location = true", "camera = false"] {
        assert!(manifest.contains(expected), "{expected} : {manifest}");
    }
    assert!(project.join("assets/icone.png").is_file());
    let (ok, said) = ryflow(&project, &["check"])?;
    assert!(ok, "{said}");
    assert!(ryflow(&project, &["test"])?.0);
    assert!(!ryflow(&folder, &["receive", "https://exemple.fr/"])?.0);
    Ok(())
}

/// Une mise à jour à distance est signée, entière, et faite pour cette application.
#[test]
fn une_mise_a_jour_se_signe() -> Outcome {
    let project = project("maj")?;
    let key = project.with_extension("cle");
    let _ = fs::remove_file(&key);
    let (ok, said) = ryflow(&project, &["key", &key.to_string_lossy()])?;
    assert!(ok, "{said}");
    let public = said.lines().find_map(|l| l.strip_prefix("clé des mises à jour, pour [updates] : ")).unwrap_or_default().to_string();
    let update = || -> Result<(bool, String), Box<dyn Error>> {
        let done =
            Command::new(env!("CARGO_BIN_EXE_ryflow")).arg("update").current_dir(&project).env("RYFLOW_SIGNING_KEY", &key).output()?;
        Ok((done.status.success(), format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr))))
    };
    let (ok, said) = update()?;
    assert!(!ok && said.contains("[updates]") && said.contains(&public), "{said}");
    let manifest = fs::read_to_string(project.join("project.ryflow"))?;
    let write = |address: &str, key: &str| {
        fs::write(project.join("project.ryflow"), format!("{manifest}\n[updates]\naddress = \"{address}\"\nkey = \"{key}\"\n"))
    };
    for (address, key) in [("http://exemple.fr/", public.as_str()), ("https://exemple.fr/maj", &public), ("https://exemple.fr/maj/", "abc")]
    {
        write(address, key)?;
        assert!(ryflow(&project, &["check"])?.1.contains("updates."), "{address} {key}");
    }
    write("https://exemple.fr/maj/", &public)?;
    let (ok, said) = update()?;
    assert!(ok, "{said}");
    let list = fs::read_to_string(project.join("build/miseajour/miseajour.txt"))?;
    let (signature, content) = list.split_once('\n').unwrap_or_default();
    assert!(signature.len() > 130 && signature.bytes().all(|b| b.is_ascii_hexdigit()));
    let content: serde_json::Value = serde_json::from_str(content)?;
    let files = content["files"].as_array().map(Vec::as_slice).unwrap_or_default();
    assert!(files.iter().any(|f| f["path"] == "index.html"));
    for file in files {
        let bytes = fs::read(project.join("build/miseajour/f").join(file["sha256"].as_str().unwrap_or_default()))?;
        assert_eq!(file["size"], bytes.len());
    }
    // L'hôte construit maintenant attend bien cette mise à jour-là.
    assert!(ryflow(&project, &["build", "--target", "ios"])?.0);
    let info = fs::read_to_string(project.join("build/ios/Info.plist"))?;
    assert!(
        info.contains(content["host"].as_str().unwrap_or("?")) && info.contains(&public) && !info.contains("NSAllowsLocalNetworking"),
        "{info}"
    );
    let (ok, again) = update()?;
    assert!(ok && fs::read_to_string(project.join("build/miseajour/miseajour.txt"))? == list, "la même : {again}");
    // Une adresse de cette machine ne se publie pas.
    write("http://localhost:8099/", &public)?;
    assert!(!ryflow(&project, &["build", "--target", "ios", "--profile", "release"])?.0);
    Ok(())
}

/// Une commande, avec un catalogue de cette machine.
fn with_catalog(folder: &Path, catalog: &Path, words: &[&str]) -> Result<(bool, String), Box<dyn Error>> {
    let done = Command::new(env!("CARGO_BIN_EXE_ryflow")).args(words).current_dir(folder).env("RYFLOW_CATALOGUE", catalog).output()?;
    Ok((done.status.success(), format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr))))
}

/// Les extensions du catalogue de RYFLOW s'ajoutent, marchent et se retirent.
#[test]
fn les_extensions_du_catalogue() -> Outcome {
    let project = project("extensions")?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalogue");
    let catalog = project.with_file_name("catalogue");
    let (ok, said) = ryflow(&project, &["catalogue", &source.to_string_lossy(), &catalog.to_string_lossy()])?;
    assert!(ok, "{said}");
    let run = |words: &[&str]| with_catalog(&project, &catalog, words);
    let before = fs::read_to_string(project.join("project.ryflow"))?;
    let names = ["cartes", "verres", "aurore", "tableur", "referencement", "audit"];
    for name in names {
        let (ok, said) = run(&["add", name])?;
        assert!(ok && said.contains("ne demande rien"), "{said}");
        let tests = project.join("extensions").join(name).join("tests");
        if tests.is_dir() {
            let done = Command::new("rythme").args(["test", "tests"]).current_dir(tests.join("..")).output()?;
            assert!(done.status.success(), "{name} : {}", String::from_utf8_lossy(&done.stdout));
        }
    }
    assert!(run(&["search", "csv"])?.1.contains("tableur") && !run(&["add", "cartes"])?.0);
    let manifest = fs::read_to_string(project.join("project.ryflow"))?;
    fs::write(project.join("project.ryflow"), format!("{manifest}\n[theme]\nfrom = \"aurore\"\nradius = 8\n"))?;
    fs::write(
        project.join("src/app.ry"),
        "use ryflow/ui\nuse cartes\nuse verres\nfn init() = 0\nfn act(etat _action _valeur) = etat + 1\nfn view(etat) = ui.column({gap: 8} [ui.heading(\"a\") cartes.chiffre(etat \"b\" \"+ 1\") cartes.avis(\"c\" 4 \"d\") cartes.prix(\"e\" \"f\" [\"g\"] \"h\" \"i\") ui.glass_card(verres.bulle [ui.paragraph(\"j\")])])\n",
    )?;
    same_page(&project)?;
    let page = fs::read_to_string(project.join("build/web/index.html"))?;
    assert!(page.contains("#5b2bd9") && page.contains("8px"), "le thème de l'extension, sous celui du projet");
    assert!(fs::read_to_string(project.join("build/web/robots.txt"))?.starts_with("User-agent"));
    assert!(!fs::read_to_string(project.join("build/web/_ryflow/app.ry"))?.contains("fn vide("), "seul ce qui sert part");
    assert!(run(&["run", "audit/ecran"])?.1.contains("composants"));
    fs::write(project.join("prix.csv"), "nom;prix\nPain;1,20\n")?;
    assert!(run(&["import", "prix.csv"])?.0 && !run(&["import", "prix.csv"])?.0);
    assert_eq!(fs::read_to_string(project.join("assets/prix.json"))?, "[{\"nom\": \"Pain\", \"prix\": 1.2}]");
    fs::write(project.join("project.ryflow"), manifest)?;
    for name in names {
        assert!(run(&["remove", name])?.0);
    }
    assert_eq!(fs::read_to_string(project.join("project.ryflow"))?, before);
    let journal = fs::read_to_string(project.join(".ryflow/journal.log"))?;
    assert!(journal.contains("add tableur : fait") && journal.contains("add cartes : refusé") && !journal.contains(" check "), "{journal}");
    let (ok, said) = with_catalog(project.parent().ok_or("pas de dossier")?, &catalog, &["new", "Boutique", "--template", "vitrine"])?;
    let shop = project.with_file_name("Boutique");
    assert!(ok && ryflow(&shop, &["lint"])?.1.contains("0 conseil") && ryflow(&shop, &["test"])?.0, "{said}");
    Ok(())
}

/// Une extension ne fait que ce qu'elle déclare, et ne reçoit que ce que le projet accepte.
#[test]
fn une_extension_reste_a_sa_place() -> Outcome {
    let project = project("isolee")?;
    let parent = project.parent().ok_or("pas de dossier")?.to_path_buf();
    assert!(ryflow(&parent, &["new", "Ma-Carte", "--extension"])?.0);
    let own = parent.join("Ma-Carte");
    let about = fs::read_to_string(own.join("extension.ryflow"))?;
    let retry = |code: &str, about: &str| -> Result<(bool, String), Box<dyn Error>> {
        let _ = ryflow(&project, &["remove", "ma_carte"])?;
        fs::write(own.join("src/main.ry"), code)?;
        fs::write(own.join("extension.ryflow"), about)?;
        ryflow(&project, &["add", "../Ma-Carte/"])
    };
    let (ok, said) = retry(&fs::read_to_string(own.join("src/main.ry"))?, &about)?;
    assert!(ok, "{said}");
    // Elle se sert de la position : sans le dire, puis en le disant à un projet qui ne l'accepte pas.
    let spy = "use ryflow/device\nfn ou(action) = device.locate(action)\n";
    assert!(retry(spy, &about)?.1.contains("sans le déclarer"));
    let asking = about.replace("kinds", "permissions = [\"location\"]\nkinds");
    let (ok, said) = retry(spy, &asking)?;
    assert!(!ok && said.contains("si vous l'acceptez") && !ryflow(&project, &["check"])?.0, "{said}");
    // Un outil n'a ni fichiers ni réseau, et ce qu'il écrit ne s'exécute pas.
    let tool = format!("{}\n[points.tools]\nlire = \"main\"\n", about.replace("[\"components\"]", "[\"tool\"]"));
    assert!(retry("fn outil(_quoi) = unwrap(read_file(\"/etc/passwd\"))\n", &tool)?.0);
    let (ok, said) = ryflow(&project, &["run", "ma_carte/lire"])?;
    assert!(!ok && !said.contains("root:"), "{said}");
    let build = format!("{}\n[points]\nbuild = \"main\"\n", about.replace("[\"components\"]", "[\"build\"]"));
    for (path, said_so) in [("a.js", "rien qui s'exécute"), ("../a.txt", "pas un chemin"), ("_ryflow/a.txt", "pas un chemin")] {
        assert!(retry(&format!("fn fichiers(_quoi) = [[\"{path}\" \"x\"]]\n"), &build)?.0);
        let (ok, said) = ryflow(&project, &["build"])?;
        assert!(!ok && said.contains(said_so), "{path} : {said}");
    }
    // Un fichier du catalogue changé en route n'est pas ajouté.
    let catalog = parent.join("vitrine");
    fs::create_dir_all(parent.join("sources"))?;
    let _ = fs::remove_dir_all(parent.join("sources/ma_carte"));
    fs::rename(&own, parent.join("sources/ma_carte"))?;
    assert!(ryflow(&parent, &["catalogue", "sources", "vitrine"])?.0);
    assert!(ryflow(&project, &["remove", "ma_carte"])?.0);
    let bundle = fs::read_dir(&catalog)?.flatten().map(|e| e.path()).find(|p| !p.ends_with("index.json")).ok_or("rien")?;
    fs::write(&bundle, fs::read_to_string(&bundle)?.replace("[[", "[ ["))?;
    let (ok, said) = with_catalog(&project, &catalog, &["add", "ma_carte"])?;
    assert!(!ok && said.contains("n'est pas celui du catalogue") && !project.join("extensions/ma_carte").exists(), "{said}");
    Ok(())
}

/// Un écran qui change sans qu'on l'ait voulu se voit.
#[test]
fn chaque_ecran_se_compare() -> Outcome {
    let project = project("ecrans")?;
    let run = |words: &[&str]| -> Result<(bool, String), Box<dyn Error>> {
        // Sans navigateur : les pages seules, partout les mêmes.
        let done =
            Command::new(env!("CARGO_BIN_EXE_ryflow")).args(words).current_dir(&project).env("RYFLOW_NAVIGATEUR", "/aucun").output()?;
        Ok((done.status.success(), format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr))))
    };
    let app = |text: &str| {
        format!(
            "use ryflow/ui\nfn init() = {{screen: []}}\nfn act(etat _action _valeur) = etat\nfn view(etat) = match etat.screen\n  [\"a\" n] -> ui.column({{}} [ui.heading(\"{text}\")])\n  _ -> ui.column({{}} [ui.heading(\"Un\") ui.link(\"b\" \"/a/2\")])\nend\n"
        )
    };
    fs::write(project.join("src/app.ry"), app("Deux"))?;
    assert!(run(&["test", "--ecrans"])?.1.contains("jamais gardé"));
    let (ok, said) = run(&["test", "--ecrans", "--garder"])?;
    assert!(ok && said.contains("2 écran(s)") && project.join("tests/ecrans/a-2.html").is_file(), "{said}");
    assert!(run(&["test", "--ecrans"])?.0);
    fs::write(project.join("src/app.ry"), app("Trois"))?;
    let (ok, said) = run(&["test", "--ecrans"])?;
    assert!(!ok && said.contains("a-2.html : la page a changé") && !said.contains("accueil"), "{said}");
    Ok(())
}

fn write_package(folder: &Path, word: &str) -> Outcome {
    fs::create_dir_all(folder.join("src"))?;
    fs::write(folder.join("rythme.toml"), "name = \"outils\"\nversion = \"1.0.0\"\nentry = \"src/outils.ry\"\n")?;
    fs::write(folder.join("src/outils.ry"), format!("use texte\nfn dire() = texte.fort(\"{word}\")\n"))?;
    Ok(fs::write(folder.join("src/texte.ry"), "fn fort(t) = upper(t)\n")?)
}

/// Un paquet d'un dossier : dans l'écran, dans le navigateur, dans les tests et sur le serveur.
#[test]
fn un_paquet_sert_partout() -> Outcome {
    let project = project("paquet")?;
    write_package(&project.join("../outils"), "bonjour")?;
    write_view(&project, "ui.heading(outils.dire() + texte.fort(\"é\"))")?;
    let path = project.join("src/app.ry");
    fs::write(&path, format!("use outils\nuse outils/texte\n{}", fs::read_to_string(&path)?))?;
    let (ok, said) = ryflow(&project, &["build"])?;
    assert!(!ok && said.contains("outils"), "{said}");
    add_to_manifest(&project, "[dependencies]\noutils = { path = \"../outils\" }")?;
    fs::write(project.join("tests/app_test.ry"), "use outils\ntest \"a\"\n  assert_eq(outils.dire() \"BONJOUR\")\nend\n")?;
    fs::create_dir_all(project.join("server"))?;
    fs::write(
        project.join("server/api.ry"),
        "use outils\nfn routes(serveur) = serveur |> on_get(\"/api\" fn(req) = json(outils.dire()))\n",
    )?;
    for words in [&["install"][..], &["check"], &["lint"], &["test"], &["build"]] {
        let (ok, said) = ryflow(&project, words)?;
        assert!(ok, "{words:?} : {said}");
    }
    assert!(fs::read_to_string(project.join("build/web/index.html"))?.contains(">BONJOURÉ</h1>"));
    // Copié ailleurs, le serveur marche encore.
    let away = project.join("../ailleurs");
    let _ = fs::remove_dir_all(&away);
    fs::rename(project.join("build/server"), &away)?;
    let checked = Command::new("facile").args(["check", "."]).current_dir(&away).output()?;
    assert!(checked.status.success() && away.join("paquets/outils/src/texte.ry").is_file(), "{}", String::from_utf8_lossy(&checked.stdout));
    // Dans le navigateur aussi.
    fs::write(
        &path,
        "use ryflow/ui\nuse outils\nfn init() = {n: 1}\nfn act(etat action valeur) = etat\nfn view(etat) = ui.column({} [ui.heading(outils.dire())])\n",
    )?;
    same_page(&project)?;
    // Sans paquet, rythme.toml s'en va ; le nôtre n'écrase jamais celui de quelqu'un.
    assert!(project.join("rythme.toml").is_file());
    fs::write(project.join("rythme.toml"), "name = \"a\"\nversion = \"1.0.0\"\n")?;
    assert!(ryflow(&project, &["check"])?.1.contains("n'est pas de RYFLOW"));
    Ok(())
}

/// Un paquet de git : téléchargé par `ryflow install`, au commit de `rythme.lock`.
#[test]
fn un_paquet_de_git_se_telecharge() -> Outcome {
    let project = project("git")?;
    let source = project.join("../depot");
    write_package(&source, "un")?;
    for words in [
        &["init", "-q"][..],
        &["add", "-A"],
        &["-c", "user.name=a", "-c", "user.email=a@exemple.fr", "-c", "commit.gpgsign=false", "commit", "-qm", "a"],
        &["tag", "v1"],
    ] {
        assert!(Command::new("git").args(words).current_dir(&source).status()?.success());
    }
    write_view(&project, "ui.heading(outils.dire())")?;
    let path = project.join("src/app.ry");
    fs::write(&path, format!("use outils\n{}", fs::read_to_string(&path)?))?;
    add_to_manifest(&project, "[dependencies]\noutils = { git = \"https://paquets.exemple.fr/outils\", tag = \"v1\" }")?;
    // L'adresse mène au dépôt d'à côté : aucun réseau.
    let run = |word: &str| -> Result<(bool, String), Box<dyn Error>> {
        let output = Command::new(env!("CARGO_BIN_EXE_ryflow"))
            .arg(word)
            .current_dir(&project)
            .env("RYTHME_HOME", project.join("../rythme"))
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", format!("url.file://{}.insteadOf", fs::canonicalize(&source)?.display()))
            .env("GIT_CONFIG_VALUE_0", "https://paquets.exemple.fr/outils")
            .output()?;
        Ok((output.status.success(), String::from_utf8(output.stdout)? + &String::from_utf8(output.stderr)?))
    };
    let (ok, said) = run("build")?;
    assert!(!ok && said.contains("install"), "{said}");
    let (ok, said) = run("install")?;
    assert!(ok && fs::read_to_string(project.join("rythme.lock"))?.contains("commit = "), "{said}");
    let (ok, said) = run("build")?;
    assert!(ok && fs::read_to_string(project.join("build/web/index.html"))?.contains(">UN</h1>"), "{said}");
    Ok(())
}

/// Chaque profil fait ce qu'il dit, et rien ne reste de celui d'avant.
#[test]
fn chaque_profil_a_son_effet() -> Outcome {
    let project = project("profils")?;
    let app = project.join("src/app.ry");
    fs::write(&app, format!("# note pour moi\n{}", fs::read_to_string(&app)?))?;
    fs::create_dir_all(project.join("assets"))?;
    fs::write(project.join("assets/été 1.txt"), "a")?;
    let web = project.join("build/web");
    let read = |name: &str| fs::read_to_string(web.join(name)).unwrap_or_default();
    let mut versions = Vec::new();
    for (profile, comments, log, kept, first) in [
        ("release", false, false, true, false),
        ("development", true, false, false, false),
        ("release-performance", false, false, true, true),
        ("debug", true, true, false, false),
        ("release-optimized", false, false, true, false),
        ("release-small", false, false, false, false),
    ] {
        let (ok, said) = ryflow(&project, &["build", "--profile", profile])?;
        assert!(ok, "{profile} : {said}");
        let (page, program, worker) = (read("index.html"), read("_ryflow/app.ry"), read("sw.js"));
        assert_eq!(program.contains("# note pour moi"), comments, "{profile}");
        assert_eq!(program.contains("_journal = true"), log, "{profile}");
        assert_eq!(page.contains("rel=\"manifest\"") && page.contains("rel=\"preload\""), kept, "{profile}");
        assert_eq!(web.join("_ryflow/garde.js").exists() && web.join("_ryflow/app.webmanifest").exists(), kept, "{profile}");
        assert_eq!(worker.contains("D_ABORD = true"), first, "{profile}");
        assert_eq!(worker.contains("unregister"), !kept, "{profile}");
        assert_eq!(worker.contains("\"assets/%C3%A9t%C3%A9%201.txt\""), kept, "{profile}");
        versions.push(worker);
    }
    // La même application donne la même version : rien à retélécharger.
    assert_eq!(versions[0], versions[4]);
    let manifest = fs::read_to_string(project.join("project.ryflow"))?;
    fs::write(project.join("project.ryflow"), manifest.replace("ios = true", "ios = false"))?;
    // Sans rien dire, on publie ; un autre contenu est une autre version.
    fs::write(project.join("assets/été 1.txt"), "b")?;
    assert!(ryflow(&project, &["build"])?.0);
    assert!(read("sw.js").contains("PROGRAMME") && read("sw.js") != versions[0]);
    for (words, expected) in [
        (&["build", "--profile", "vite"][..], "n'est pas un profil"),
        (&["build", "--target", "ios"], "ios = true"),
        (&["build", "--profile"], "je ne connais pas"),
    ] {
        let (ok, said) = ryflow(&project, words)?;
        assert!(!ok && said.contains(expected), "{said}");
    }
    fs::write(project.join("assets/icone.png"), "pas une image")?;
    let (ok, said) = ryflow(&project, &["build"])?;
    assert!(!ok && said.contains("PNG carrée"), "{said}");
    Ok(())
}

/// Un projet d'une version d'avant : l'erreur dit quoi faire, et `install` le fait.
#[test]
fn la_bibliotheque_se_met_a_jour() -> Outcome {
    let project = project("ancienne")?;
    let library = project.join("src/ryflow/ui.ry");
    let new = fs::read_to_string(&library)?;
    fs::write(&library, new.replace("fn heading(", "fn titre("))?;
    let (ok, said) = ryflow(&project, &["check"])?;
    assert!(!ok && said.contains("`ryflow install` le remplace"), "{said}");
    let (ok, said) = ryflow(&project, &["install"])?;
    assert!(ok && said.contains("+ src/ryflow/ui.ry"), "{said}");
    assert_eq!(fs::read_to_string(&library)?, new);
    let (ok, said) = ryflow(&project, &["check"])?;
    assert!(ok, "{said}");
    Ok(())
}

/// Un fichier que plusieurs autres utilisent garde sa place dans l'application
/// assemblée, et un texte de plusieurs lignes n'y définit rien.
#[test]
fn les_fichiers_partages_s_assemblent() -> Outcome {
    let project = project("partages")?;
    fs::write(project.join("src/langue.ry"), "code = \"fr\"\n")?;
    fs::write(project.join("src/a.ry"), "use langue\nmot = \"a-{langue.code}\"\n")?;
    fs::write(project.join("src/b.ry"), "use langue\nuse seul\nmot = \"b-{langue.code}{seul.x}\ny = \\\"fin\\\"\n\"\n")?;
    fs::write(project.join("src/seul.ry"), "x = 1\n")?;
    fs::write(
        project.join("src/app.ry"),
        "use ryflow/ui\nuse a\nuse b\nfn init() = {}\nfn act(etat _action _valeur) = etat\nfn view(_etat) = ui.column({} [ui.heading(a.mot) ui.paragraph(b.mot)])\n",
    )?;
    let (ok, said) = ryflow(&project, &["build"])?;
    assert!(ok, "{said}");
    let page = fs::read_to_string(project.join("build/web/index.html"))?;
    assert!(page.contains("a-fr") && page.contains("b-fr1\ny = &quot;fin&quot;"), "{page}");
    Ok(())
}

#[test]
fn une_attente_se_verifie() -> Outcome {
    let project = project("attente")?;
    let path = project.join("src/app.ry");
    let write = |ask: &str| {
        fs::write(
            &path,
            format!(
                "use ryflow/ui\nuse ryflow/net\nuse ryflow/time\nfn init() = {{heure: 0}}\nfn act(etat action valeur) = match action\n  \"partir\" -> net.with(etat [{ask}])\n  \"tic\" -> {{heure: valeur + 1}}\nend\nfn view(etat) = ui.column({{}} [ui.heading(\"{{etat.heure}}\") ui.button(\"Partir\") |> ui.on_press(\"partir\")])\n"
            ),
        )
    };
    write("time.later(1.5 \"tic\")")?;
    let (ok, said) = ryflow(&project, &["check"])?;
    assert!(ok, "{said}");
    for (ask, wanted) in [
        ("time.later(-1 \"tic\")", "de 0 à 86400 secondes"),
        ("time.later(1 \"tic\" 3)", "après la réponse `tic`, plus tard"),
        ("time.later(1 \"tac\")", "tac"),
    ] {
        write(ask)?;
        let (ok, said) = ryflow(&project, &["check"])?;
        assert!(!ok && said.contains(wanted), "{ask} : {said}");
    }
    Ok(())
}

#[test]
fn partager_et_copier_se_verifient() -> Outcome {
    let project = project("partage")?;
    let path = project.join("src/app.ry");
    let write = |ask: &str| {
        fs::write(
            &path,
            format!(
                "use ryflow/ui\nuse ryflow/net\nuse ryflow/device\nuse ryflow/base\nfn init() = {{dit: \"rien\"}}\nfn act(etat action valeur) = match action\n  \"partager\" -> net.with(etat [{ask}])\n  \"fait\" -> match valeur\n    Ok(_) -> {{dit: \"oui\"}}\n    Err(raison) -> {{dit: raison}}\n  end\nend\nfn view(etat) = ui.column({{}} [ui.heading(etat.dit) ui.button(\"Partager\") |> ui.on_press(\"partager\")])\n"
            ),
        )
    };
    let manifest = project.join("project.ryflow");
    let before = fs::read_to_string(&manifest)?;
    for (ask, name) in [
        ("device.locate(\"fait\")", "location"),
        ("device.notify({title: \"a\"} \"fait\")", "notifications"),
        ("device.record(5 \"fait\")", "microphone"),
        ("device.unlock(\"Voir\" \"fait\")", "biometrics"),
    ] {
        write(ask)?;
        for word in ["check", "build"] {
            let (ok, said) = ryflow(&project, &[word])?;
            assert!(!ok && said.contains(&format!("`{name} = true`")), "{word} {ask} : {said}");
        }
    }
    fs::write(
        &manifest,
        before
            .replace("location = false", "location = true")
            .replace("notifications = false", "notifications = true")
            .replace("microphone = false", "microphone = true")
            .replace("biometrics = false", "biometrics = true"),
    )?;
    for ask in [
        "device.share({url: \"#/tache/3\" title: \"a\"} \"fait\")",
        "device.copy(\"a\" \"fait\")",
        "device.photo(\"fait\")",
        "device.locate(\"fait\")",
        "device.notify({title: \"a\" to: \"#/b\" after: 60} \"fait\") device.forget()",
        "device.record(5 \"fait\")",
        "device.haptic(\"success\") device.can(\"fait\") device.resumed(\"fait\")",
        "device.open(\"tel:+33612345678\") device.open(\"https://exemple.fr\" \"fait\") device.unlock(\"Voir\" \"fait\")",
        "device.hide(\"jeton\" \"a\") device.reveal(\"jeton\" \"fait\") device.erase(\"jeton\")",
        "device.file([\".csv\"] \"fait\") device.save(\"a.csv\" \"a\") device.contact(\"fait\") device.paste(\"fait\")",
        "device.awake() device.badge(3) device.info(\"fait\")",
        "base.store(\"notes\" 1 {a: 2}) base.store_all(\"notes\" [[\"b\" 3]] \"fait\") base.one(\"notes\" \"b\" \"fait\") base.query(\"notes\" {by: \"a\"} \"fait\") base.total(\"notes\" \"fait\") base.delete(\"notes\" \"b\") base.empty(\"notes\")",
    ] {
        write(ask)?;
        let (ok, said) = ryflow(&project, &["build"])?;
        assert!(ok, "{said}");
        let script = fs::read_to_string(project.join("build/web/_ryflow/facile.js"))?;
        assert!(script.contains("? ryflowAppareil : fetch") && script.contains("async function ryflowAppareil"));
        assert!(ryflow(&project, &["check"])?.0);
    }
    for (ask, wanted) in [
        ("device.share({title: \"a\"} \"fait\")", "au moins `text` ou `url`"),
        ("device.share({url: \"javascript:a\"} \"fait\")", "n'est pas une adresse"),
        ("device.copy(3 \"fait\")", "attend un texte"),
        ("device.haptic(\"fort\")", "attend \"light\""),
        ("device.record(90 \"fait\")", "de 1 à 60"),
        ("device.open(\"javascript:a\")", "tel:, sms: ou mailto:"),
        ("device.unlock(\" \" \"fait\")", "attend une raison"),
        ("device.reveal(\"\" \"fait\")", "attend un nom"),
        ("device.reveal(\"a\" \"\")", "ne peut pas nommer une action"),
        ("device.file([\"csv\"] \"fait\")", "des fins de nom"),
        ("device.save(\"../a\" \"a\")", "un nom de fichier"),
        ("device.badge(-1)", "de 0 à 9999"),
        ("base.store(\"mes notes\" \"a\" 1)", "se nomme avec des lettres"),
        ("base.one(\"notes\" \"\" \"fait\")", "de 1 à 200"),
        ("device.notify({title: \"\"} \"fait\")", "avec un titre"),
        ("device.notify({title: \"a\" to: \"https://a.fr\"} \"fait\")", "est un écran"),
        ("device.notify({title: \"a\" after: 9999999} \"fait\")", "trente jours"),
    ] {
        write(ask)?;
        let (ok, said) = ryflow(&project, &["check"])?;
        assert!(!ok && said.contains(wanted), "{ask} : {said}");
    }
    Ok(())
}

#[test]
fn chaque_ligne_d_un_menu_s_essaie() -> Outcome {
    let project = project("menu")?;
    let write = |last: &str| {
        fs::write(
            project.join("src/app.ry"),
            format!(
                "use ryflow/ui\nfn init() = {{n: 0}}\nfn act(etat _action valeur) = match valeur\n  \"un\" -> {{n: 1}}\n  \"{last}\" -> {{n: 2}}\nend\nfn view(etat) = ui.column({{}} [ui.heading(\"{{etat.n}}\") ui.menu(\"Plus\" [[\"un\" \"Un\"] [\"deux\" \"Deux\"]]) |> ui.on_change(\"plus\")])\n"
            ),
        )
    };
    write("deux")?;
    let (ok, said) = ryflow(&project, &["check"])?;
    assert!(ok, "{said}");
    write("trois")?;
    let (ok, said) = ryflow(&project, &["check"])?;
    assert!(!ok && said.contains("après l'action `plus`"), "{said}");
    Ok(())
}

#[test]
fn le_fond_se_courbe_seulement_quand_il_le_faut() -> Outcome {
    let project = project("courbe")?;
    let manifest = fs::read_to_string(project.join("project.ryflow"))?;
    let manifest = manifest.lines().filter(|l| !l.trim_start().starts_with("backdrop")).collect::<Vec<_>>().join("\n");
    for (backdrop, material, wanted) in [("color", "liquid", true), ("color", "frosted", false), ("plain", "liquid", false)] {
        let theme = format!("[theme]\nbackdrop = \"{backdrop}\"");
        let text = if manifest.contains("[theme]") { manifest.replacen("[theme]", &theme, 1) } else { format!("{manifest}\n\n{theme}\n") };
        fs::write(project.join("project.ryflow"), text)?;
        fs::write(
            project.join("src/app.ry"),
            format!(
                "use ryflow/ui\nfn init() = {{n: 0}}\nfn act(etat _action _valeur) = {{n: etat.n + 1}}\nfn view(etat) = ui.glass_card({{material: \"{material}\"}} [ui.heading(\"{{etat.n}}\") ui.button(\"Plus\") |> ui.on_press(\"plus\")])\n"
            ),
        )?;
        let (ok, said) = ryflow(&project, &["build"])?;
        assert!(ok, "{said}");
        let html = fs::read_to_string(project.join("build/web/index.html"))?;
        let worker = fs::read_to_string(project.join("build/web/sw.js"))?;
        assert_eq!(project.join("build/web/_ryflow/verre.js").exists(), wanted, "{backdrop} {material}");
        assert_eq!(html.contains("<script defer src=\"_ryflow/verre.js?v="), wanted, "{backdrop} {material}");
        assert_eq!(worker.contains("_ryflow/verre.js"), wanted && worker.contains("_ryflow/app.ry"), "{backdrop} {material}");
    }
    Ok(())
}
