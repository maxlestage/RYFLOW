//! Une signature Ed25519 : une clé privée, gardée hors du projet, et sa clé publique, à montrer.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use p256::pkcs8::EncodePublicKey;
use ryflow_core::{Error, Result};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::Path;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn bytes<const N: usize>(text: &str, what: &str) -> Result<[u8; N]> {
    let text = text.trim();
    let read = |i: usize| text.get(i * 2..i * 2 + 2).and_then(|t| u8::from_str_radix(t, 16).ok());
    let all: Option<Vec<u8>> = (0..N).map(read).collect();
    all.filter(|_| text.len() == N * 2)
        .and_then(|a| a.try_into().ok())
        .ok_or_else(|| Error::Invalid(format!("{what} attend {} chiffres et lettres de a à f", N * 2)))
}

/// La clé privée. Elle ne s'affiche jamais.
pub struct Key(SigningKey);

impl Key {
    /// Écrit une clé neuve dans un fichier qui n'existe pas, lisible par son auteur seul.
    pub fn create(path: &Path) -> Result<Key> {
        let mut seed = [0; 32];
        getrandom::fill(&mut seed).map_err(|e| Error::Invalid(format!("pas de hasard sur cette machine : {e}")))?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(path).map_err(|e| Error::io(path, e))?;
        writeln!(file, "{}", hex(&seed)).map_err(|e| Error::io(path, e))?;
        Ok(Key(SigningKey::from_bytes(&seed)))
    }

    /// Lit une clé écrite par [`Key::create`].
    pub fn read(path: &Path) -> Result<Key> {
        let text = fs::read_to_string(path).map_err(|e| Error::io(path, e))?;
        bytes(&text, "la clé privée").map(|seed| Key(SigningKey::from_bytes(&seed)))
    }

    /// Sa clé publique.
    pub fn public(&self) -> PublicKey {
        PublicKey(self.0.verifying_key())
    }

    /// La clé des mises à jour à distance : une autre, tirée de celle-ci, que tous les téléphones
    /// savent vérifier eux-mêmes.
    pub fn updates(&self) -> Result<UpdateKey> {
        let seed = Sha256::new().chain_update(b"ryflow mises a jour\0").chain_update(self.0.to_bytes()).finalize();
        let wrong = |_| Error::Invalid("cette clé ne peut pas signer de mise à jour : faites-en une autre".to_string());
        p256::ecdsa::SigningKey::from_slice(&seed).map(UpdateKey).map_err(wrong)
    }

    /// La signature d'un contenu, en texte.
    pub fn sign(&self, content: &[u8]) -> String {
        format!("{}\n", hex(&self.0.sign(content).to_bytes()))
    }
}

/// La clé qui signe les mises à jour à distance.
pub struct UpdateKey(p256::ecdsa::SigningKey);

impl UpdateKey {
    /// Sa clé publique, comme l'attend `[updates]` de `project.ryflow`.
    pub fn public(&self) -> Result<String> {
        let wrong = |_| Error::Invalid("cette clé publique ne s'écrit pas".to_string());
        self.0.verifying_key().to_public_key_der().map(|der| hex(der.as_bytes())).map_err(wrong)
    }

    /// La signature d'un contenu, en texte.
    pub fn sign(&self, content: &[u8]) -> String {
        let signature: p256::ecdsa::DerSignature = self.0.sign(content);
        hex(signature.as_bytes())
    }
}

/// La clé publique : elle vérifie, et ne signe pas.
pub struct PublicKey(VerifyingKey);

impl PublicKey {
    /// Lit une clé publique.
    pub fn parse(text: &str) -> Result<PublicKey> {
        let wrong = |_| Error::Invalid("ce n'est pas une clé publique".to_string());
        VerifyingKey::from_bytes(&bytes(text, "la clé publique")?).map(PublicKey).map_err(wrong)
    }

    /// Cette signature est-elle de cette clé, pour ce contenu ?
    pub fn verify(&self, content: &[u8], signature: &str) -> Result<()> {
        let signature = Signature::from_bytes(&bytes(signature, "la signature")?);
        self.0.verify_strict(content, &signature).map_err(|_| Error::Invalid("la signature n'est pas de cette clé".to_string()))
    }
}

impl std::fmt::Display for PublicKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&hex(self.0.as_bytes()))
    }
}
