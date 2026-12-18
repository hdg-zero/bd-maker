# Journal des modifications

Toutes les évolutions notables de BD Maker sont consignées ici.
Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) ;
versionnage : [SemVer](https://semver.org/lang/fr/).

## [Non publié]

### Ajouté
- Documentation : README refait, `docs/architecture.md`, `docs/format-bdm.md`,
  `docs/fabriquer-un-album.md`, `CONTRIBUTING.md`, `SECURITY.md`, ce journal.
- `outils/generer_images.py` (génération des images d'un scénario) et
  `exemples/scenario-minimal.json`.
- CI : formatage, Clippy, tests, documentation, version minimale de Rust, cargo-deny ;
  Dependabot ; modèles de tickets et de PR.
- Configuration du dépôt : `.gitattributes`, `.editorconfig`, `rust-toolchain.toml`,
  `clippy.toml`, `ruff.toml`.

### Modifié
- `clippy::pedantic`, `missing_docs` et `rust_2018_idioms` activés pour tout l'espace de
  travail ; toute l'API publique est documentée.
- Version minimale de Rust corrigée de 1.88 à 1.92 (exigée par `rfd` 0.18 et
  `rusqlite` 0.43).
- Chaîne Rust figée à 1.100.1 (`rust-toolchain.toml`), utilisée telle quelle par la CI :
  rustfmt et Clippy donnent le même résultat en local et en CI.

### Corrigé
- `assembler_album` : plus de panique quand une bulle est plus grande que sa case.

### Sécurité
- `serde_json` mis à jour en 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650,
  RUSTSEC-2026-0659) ; dépendances retirées (yanked) remplacées.

## [0.1.0] — 2026-11-19

Premier état fonctionnel, développé avant la création du dépôt.

### Ajouté
- `bd-core` : modèle projet → chapitres → planches → cases → bulles, personnages ;
  commandes réversibles ; annuler/rétablir avec fusion de la frappe ; 14 gabarits ;
  formes de bulles (11 types).
- `bd-store` : fichier `.bdm` SQLite (journal, instantanés, versions nommées, images
  BLAKE3), verrou exclusif, récupération après plantage, export « dossier ouvert ».
- `bd-render` : rendu des planches et de la couverture, lettrage Patrick Hand / Bangers,
  export PDF 300 dpi ; exemples `assembler_album`, `exporter_album`, `nuancier_bulles`.
- `bd-ai` : dessin d'une case via OpenRouter (Recraft), stockage de la clé.
- `bd-app` : interface iced (accueil, Écrire, Découper, Mettre en planche, inspecteur,
  palette `Ctrl+K`), bulles éditables et déplaçables, export PDF.

