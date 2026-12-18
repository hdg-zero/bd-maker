## Objet

<!-- Ce que change cette PR et pourquoi. Lier le ticket : « Corrige #12 ». -->

## Comment vérifier

<!-- Étapes pour constater le changement (commande, écran, fichier d'exemple). -->

## Liste de contrôle

- [ ] `cargo fmt --all` et `cargo clippy --workspace --all-targets` sans avertissement
- [ ] `cargo test --workspace` vert, tests ajoutés pour le comportement nouveau ou corrigé
- [ ] Documentation à jour (rustdoc, README, `docs/`) si l'API ou l'usage change
- [ ] `CHANGELOG.md` complété dans la section « Non publié »
- [ ] Format `.bdm` : aucun changement, ou `FORMAT_VERSION` incrémentée avec migration testée
