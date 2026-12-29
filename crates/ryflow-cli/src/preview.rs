//! `ryflow preview` : l'application comme elle sera publiée, pour l'essayer sur un vrai téléphone.

use crate::live::Server;
use crate::{server, web};
use ryflow_core::{Error, FACILE, Profile, Project, Result};
use std::net::UdpSocket;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// Construit et sert, jusqu'à Ctrl-C.
pub fn serve(project: &Project, port: u16) -> Result<()> {
    crate::needs(FACILE)?;
    let stop = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&stop);
    ctrlc::set_handler(move || asked.store(true, Ordering::SeqCst)).map_err(|e| Error::Invalid(e.to_string()))?;
    let chosen = project.manifest.build.profile;
    web::build(project, if chosen.is_release() { chosen } else { Profile::Release }, web::Purpose::Publish)?;
    server::build(project, web::Purpose::Publish)?;
    let mut command = FACILE.command();
    command.args(["serve", server::FOLDER]).current_dir(project.root()).env("PORT", port.to_string()).env("HOST", "0.0.0.0");
    let mut child = Server(FACILE.spawn(&mut command)?);
    println!("{} : http://localhost:{port}   (Ctrl-C pour arrêter)", project.manifest.app.name);
    if let Some(address) = address() {
        println!(
            "Sur un téléphone du même réseau : http://{address}:{port}\nSans https, un navigateur n'y donne ni l'appareil photo, ni la position, ni la version hors connexion."
        );
    }
    while !stop.load(Ordering::SeqCst) {
        if let Ok(Some(status)) = child.0.try_wait() {
            return Err(Error::tool(FACILE.name, format!("le serveur s'est arrêté ({status})")));
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

/// L'adresse de cette machine sur son réseau. Rien n'est envoyé : la machine dit seulement
/// par où elle passerait.
fn address() -> Option<std::net::IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    socket.local_addr().ok().map(|a| a.ip()).filter(|a| !a.is_loopback() && !a.is_unspecified())
}
