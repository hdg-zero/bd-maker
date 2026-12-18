# BD Maker

Studio de bandes dessinées assisté par IA, pour tout le monde : **vous racontez, l'IA dessine**.
Application de bureau 100 % Rust, Linux d'abord, sous licence Apache 2.0.

> **État : pré-version 0.1 (développement).** Le modèle de données, le fichier projet,
> l'interface (écriture, découpage, mise en planche), le lettrage, le dessin des cases par
> l'IA et l'export PDF fonctionnent. Le format `.bdm` peut encore évoluer ; il est versionné,
> et l'application refuse un fichier trop récent plutôt que de l'abîmer.
> Feuille de route : [docs/architecture.md](docs/architecture.md#feuille-de-route).

![Une planche lettrée dans l'espace « Mettre en planche »](docs/images/studio.png)

## Fonctionnalités

- **Trois espaces** : *Écrire* (titre, synopsis, style, script de chaque planche,
  personnages), *Découper* (une description par case), *Mettre en planche* (aperçu fidèle à
  l'impression, sélection d'une case ou d'une bulle).
- **Quatorze gabarits** de planche (grilles, bandes, ouverture, zigzag, final…) et découpe
  d'une case en deux.
- **Dessin des cases par l'IA** via [OpenRouter](https://openrouter.ai) (modèle Recraft par
  défaut), au format de la case, à partir du style de l'album, de la description et des
  personnages présents.
- **Lettrage BD** : onze types de bulles (parole, cri, pensée, chuchotement, carrée, radio,
  tremblante, glaciale, monstre, récitatif, onomatopée), dimensionnées d'après leur texte,
  queue courbe déplaçable, couleur de fond ; polices Patrick Hand et Bangers.
- **Export PDF** 300 dpi (couverture et planches), au rendu identique à l'aperçu.
- **Annuler/rétablir illimité**, la frappe étant regroupée en une seule étape.
- **Aucun bouton « Enregistrer »** : chaque modification est écrite sur le disque aussitôt ;
  après un plantage, le projet se rouvre avec tout le travail récupéré.
- **Palette de commandes** `Ctrl+K` : toutes les actions, planches et personnages.

| Raccourci | Action |
|---|---|
| `Ctrl+K` | Palette de commandes |
| `Ctrl+1` / `2` / `3` | Écrire / Découper / Mettre en planche |
| `Ctrl+Z`, `Ctrl+Maj+Z` (ou `Ctrl+Y`) | Annuler, rétablir |
| `Ctrl+S` | Forcer un instantané (facultatif) |
| `Page↑` / `Page↓` | Planche précédente / suivante |
| `Échap` | Fermer la palette, désélectionner |

## Installation depuis les sources

Prérequis : Rust stable (version minimale : `rust-version` dans [Cargo.toml](Cargo.toml)),
un pilote Vulkan et les bibliothèques de fenêtrage.

```sh
# Arch Linux
sudo pacman -S --needed libxkbcommon wayland vulkan-icd-loader
# Debian / Ubuntu
sudo apt install libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev libvulkan1
```

```sh
cargo run --release -p bd-app                  # écran d'accueil
cargo run --release -p bd-app -- album.bdm     # ouvre directement un projet
cargo install --locked --path crates/bd-app    # installe le binaire `bd-maker`
```

Les nouveaux projets sont créés dans `~/Documents/BD Maker/`.

### Clé OpenRouter

Le dessin des cases demande une clé [OpenRouter](https://openrouter.ai/keys). Saisissez-la
dans l'inspecteur d'une case : elle est enregistrée dans
`~/.config/bdmaker/openrouter.key` (droits `0600`). La variable d'environnement
`OPENROUTER_API_KEY`, si elle est définie, est prioritaire. La clé n'est jamais écrite dans
un fichier projet.

## Documentation

| Document | Contenu |
|---|---|
| [docs/architecture.md](docs/architecture.md) | Crates, flux des commandes, choix techniques, feuille de route |
| [docs/format-bdm.md](docs/format-bdm.md) | Le fichier projet `.bdm` : schéma, journal, instantanés, compatibilité |
| [docs/fabriquer-un-album.md](docs/fabriquer-un-album.md) | Chaîne scénario → images → `.bdm` → PDF en ligne de commande |
| [docs/lettrage.md](docs/lettrage.md) | Règles de lettrage et de découpage suivies par le moteur de rendu |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Mise en place, conventions, contrôles avant une PR |
| [CHANGELOG.md](CHANGELOG.md) | Historique des versions |
| [SECURITY.md](SECURITY.md) | Signaler une vulnérabilité, gestion des secrets |

La documentation de l'API se génère avec `cargo doc --workspace --no-deps --open`.

## Licence

Code sous licence [Apache 2.0](LICENSE) ; voir aussi [NOTICE](NOTICE). Les polices de
`assets/fonts` (Inter pour l'interface, Patrick Hand et Bangers pour le lettrage) sont sous
SIL Open Font License 1.1 : voir les fichiers `*-OFL.txt` à côté. Les dépendances sont
limitées aux licences compatibles listées dans [deny.toml](deny.toml) (aucune GPL).
