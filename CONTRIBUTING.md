# Travailler sur RYFLOW

RYFLOW est sous licence privée : voir [LICENSE](LICENSE). Une proposition n'est reprise qu'avec l'accord écrit de son auteur.

## Ce qu'il faut

- Rust stable (`rust-toolchain.toml`), `rythme` et `facile` dans le `PATH`.
- Pour Android : Java 17, Gradle 9.6 et le SDK. Pour iOS : un Mac et Xcode. `ryflow doctor` dit ce qui manque.

## Avant de proposer

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
facile check site && facile test site
```

## Les règles

- Pas de `unsafe`, de `unwrap`, de `expect` ni de `panic!` : une erreur se rend, avec ce qu'il faut faire.
- Le rendu est écrit deux fois, en Rust (`ryflow-render-web`) et en RYTHME (`live.ry`) : le test `same_page` compare les deux.
- Une crate ne se sépare que lorsque son rôle est stable. Une dépendance se justifie.
- Rien ne s'annonce sur le site avant d'exister. Chaque texte existe en français, en anglais et en espagnol.
- L'accessibilité n'est pas une option : clavier, lecteur d'écran, contraste, texte agrandi, mouvements réduits.

## Ajouter un composant

`ryflow/ui.ry` (sa fonction), `catalog.rs` (son contrat), `lib.rs` et `live.ry` (son rendu), `style.css`, `ryflow-editor` (ses arguments et son code de départ), `commande.rs` (le test qui compare les deux rendus), `docs/architecture.md`, puis la page d'accueil du site.
