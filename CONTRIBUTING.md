# Contribuer à BD Maker

## Mise en place

```sh
git clone <url-du-dépôt> bd-maker && cd bd-maker
# Dépendances système : voir README.md, section « Installation depuis les sources ».
cargo build --workspace
cargo test --workspace
```

La chaîne Rust est fixée par [`rust-toolchain.toml`](rust-toolchain.toml) (version figée, avec
`rustfmt` et `clippy`). La version minimale prise en charge est `rust-version` dans
[`Cargo.toml`](Cargo.toml) ; la CI la vérifie.

Outils facultatifs : [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) (licences
et vulnérabilités), [`ruff`](https://docs.astral.sh/ruff/) (scripts Python de `outils/`).

## Avant chaque PR

Exactement ce que vérifie la CI :

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo deny check licenses bans sources advisories
```

## Conventions de code

- **Toute modification du document passe par une `Command`** de `bd-core` (voir
  [docs/architecture.md](docs/architecture.md)). Une nouvelle commande doit avoir son
  inverse et être couverte par le test de propriétés de `crates/bd-core/tests/editing.rs`.
- **Format `.bdm`** : la sérialisation des `Command` et du `Document` est le format de
  fichier. Lire [docs/format-bdm.md](docs/format-bdm.md#faire-évoluer-le-format) avant d'y
  toucher.
- **Lints** : `clippy::pedantic` est actif ; les exceptions sont listées et justifiées dans
  `Cargo.toml`. Une exception locale s'écrit `#[expect(clippy::…, reason = "…")]`.
- **Documentation** : tout élément public est documenté (`missing_docs`), avec les sections
  `# Errors` et `# Panics` quand elles s'appliquent. Commentaires et textes en français.
- **Pas d'`unsafe`** (`forbid` dans tout l'espace de travail).
- **Dépendances** : uniquement sous une licence autorisée par [`deny.toml`](deny.toml) ;
  jamais de GPL/LGPL/AGPL.
- **Erreurs** : types `thiserror` par crate, messages en français destinés à l'utilisateur.

## Branches et commits

- `main` est toujours vert et protégé ; on y entre par PR.
- Une branche par sujet : `feat/…`, `fix/…`, `docs/…`, `refactor/…`, `chore/…`.
- Messages au format [Conventional Commits](https://www.conventionalcommits.org/fr/), en
  français : `type(portée): description` à l'infinitif, sans majuscule ni point final.
  Types : `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `ci`, `build`, `chore`.
  Portées : `core`, `store`, `render`, `ai`, `app`, `deps` (plusieurs : `feat(core,render)`).
  Exemple : `feat(render): ajouter la bulle « radio » en éclair`. Le corps explique le
  *pourquoi*.
- Chaque commit a pour auteur hdg-zero et porte les lignes
  `Co-authored-by: hdg-agent <337770171+hdg-agent@users.noreply.github.com>` et
  `Co-authored-by: hdg-zero <hdg-zero@pm.me>`.
- Chaque PR met à jour la section « Non publié » de [CHANGELOG.md](CHANGELOG.md).

## Publier une version

1. Déplacer « Non publié » vers une section datée dans `CHANGELOG.md`.
2. Mettre à jour `version` dans `[workspace.package]` de `Cargo.toml`, puis `cargo check`
   pour régénérer `Cargo.lock`.
3. Commit `chore: version X.Y.Z`, puis étiquette annotée `git tag -a vX.Y.Z -m "vX.Y.Z"`.

Le projet suit le [versionnage sémantique](https://semver.org/lang/fr/) ; avant 1.0, une
version mineure peut casser l'API, jamais la lecture des fichiers `.bdm` existants.
