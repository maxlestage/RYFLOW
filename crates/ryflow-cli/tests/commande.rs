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
    assert!(fs::read_to_string(project.join("build/web/index.html"))?.contains("<h1>Bonjour</h1>"));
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
  ui.row({} [ui.field("Nom") |> ui.on_change("nommer") ui.toggle("Oui" false)])
  ui.glass_card({material: :liquid opacity: 0.25} [ui.image("assets/a.png" "") ui.link("Site" "https://exemple.fr/?a=1&b=2")])
  ui.button("Aller") |> ui.on_press("aller") |> ui.named("aller")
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
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ryflow"));
    command.args(["dev", "--port", &port.to_string()]).current_dir(&project).stdout(Stdio::null()).stderr(Stdio::null());
    let mut dev = command.spawn()?;
    let first = wait_for(port, "<h1>Bonjour</h1>");
    write_view(&project, "ui.heading(\"Changé\")")?;
    let second = wait_for(port, "<h1>Changé</h1>");
    Command::new("kill").arg(dev.id().to_string()).status()?;
    let ended = dev.wait()?;
    assert!(first, "la première page");
    assert!(second, "la page refaite");
    assert!(ended.success() && TcpStream::connect(("127.0.0.1", port)).is_err(), "tout est arrêté");
    Ok(())
}

fn wait_for(port: u16, expected: &str) -> bool {
    (0..60).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        ask(port).is_ok_and(|page| page.contains(expected))
    })
}

/// La page, lue jusqu'à la fin ou jusqu'à ce que le serveur se taise.
fn ask(port: u16) -> std::io::Result<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_read_timeout(Some(Duration::from_millis(300)))?;
    stream.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut page = Vec::new();
    let mut part = [0; 4096];
    while let Ok(n @ 1..) = stream.read(&mut part) {
        page.extend_from_slice(&part[..n]);
    }
    Ok(String::from_utf8_lossy(&page).into_owned())
}
