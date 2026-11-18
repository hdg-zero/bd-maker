# BD Maker

Studio de bandes dessinées assisté par IA, pour tout le monde : **vous racontez, l'IA dessine**.
Application de bureau 100 % Rust (Linux d'abord), sous licence Apache 2.0.

> État : **phase 1 — socle**. Le modèle de données, le fichier projet et le shell de
> l'interface sont en place. Le canvas Vello (phase 2), l'IA via OpenRouter (phases 3 et 4)
> et les exports PDF/EPUB (phase 5) viennent ensuite.

## Lancer

```sh
# Dépendances système (Debian/Ubuntu)
sudo apt install libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev libvulkan1

cargo run --release -p bd-app            # écran d'accueil
cargo run --release -p bd-app -- album.bdm   # ouvre directement un projet
```

Les nouveaux projets sont créés dans `~/Documents/BD Maker/`.

## Ce que fait la phase 1

- **Écran d'accueil** : nouveau projet (titre + genre : album, strip, histoire courte),
  projets récents, ouverture d'un fichier.
- **Trois espaces** : *Écrire* (titre, synopsis, script de chaque planche, personnages),
  *Découper* (une phrase par case), *Mettre en planche* (aperçu de la planche, sélection
  d'une case, gabarits, découpe d'une case en deux).
- **Inspecteur contextuel** à droite, qui change selon la sélection.
- **Palette de commandes** `Ctrl+K` : toutes les actions, les planches, les personnages.
- **Annuler/rétablir illimité** (`Ctrl+Z`, `Ctrl+Maj+Z`), la frappe est regroupée en une étape.
- **Aucun bouton « Enregistrer » nécessaire** : chaque modification est écrite sur le disque
  immédiatement. Après un plantage, le projet se rouvre avec tout le travail récupéré.

| Raccourci | Action |
|---|---|
| `Ctrl+K` | Palette de commandes |
| `Ctrl+1` / `2` / `3` | Écrire / Découper / Mettre en planche |
| `Ctrl+Z`, `Ctrl+Maj+Z` (ou `Ctrl+Y`) | Annuler, rétablir |
| `Ctrl+S` | Forcer un instantané (facultatif) |
| `Page↑` / `Page↓` | Planche précédente / suivante |
| `Échap` | Fermer la palette, désélectionner |

## Architecture

| Crate | Rôle |
|---|---|
| `bd-core` | Modèle (projet → chapitres → planches → cases → bulles, personnages), commandes réversibles, annuler/rétablir, gabarits. Aucune dépendance UI. |
| `bd-store` | Fichier projet `.bdm` (SQLite) : journal des commandes, instantanés, versions, images dédoublonnées (BLAKE3), export « dossier ouvert ». |
| `bd-render` | Rendu des planches (illustrations recadrées, cases, bulles, lettrage) partagé par l'aperçu et l'export PDF. Bulles ajustées à leur texte, queue courbe d'un seul tenant, cris, pensées, récitatifs, onomatopées. |
| `bd-app` | Interface iced 0.14 : thème maison, espaces, inspecteur, palette, aperçu de planche. |

**Toute modification passe par une `Command`** du cœur. Appliquer une commande renvoie son
inverse : c'est l'annuler/rétablir. La même commande est ajoutée au journal du fichier : c'est
la sauvegarde. Rejouer le journal reconstruit exactement le document : c'est la récupération.

### Le fichier `.bdm`

Un seul fichier, qui est une base SQLite (`application_id` = `BDM1`) :

- `journal` : chaque commande appliquée, écrite dans sa propre transaction ;
- `snapshots` : instantanés compressés (zstd) du document, automatiques (toutes les 30 s
  d'activité au plus, 10 conservés) ou nommés (historique des versions) ;
- `images` : illustrations rangées par empreinte BLAKE3 ;
- `meta` : version du format, état de la session (ouverte/fermée).

Le fichier est verrouillé tant qu'il est ouvert (deux fenêtres ne peuvent pas modifier le même
projet). À la fermeture, il est compacté en un seul fichier, sans fichiers `-wal` à côté.

### Fabriquer un album à partir d'un scénario

`crates/bd-render/examples` contient deux outils :

```sh
# Proportions de chaque case (pour générer les images au bon format)
cargo run --release -p bd-render --example assembler_album -- plan scenario.json plan.json
# Scénario + images -> projet .bdm (bulles dimensionnées et placées automatiquement)
cargo run --release -p bd-render --example assembler_album -- album scenario.json images/ album.bdm
# Projet -> PDF (couverture + planches) et PNG à 300 dpi
cargo run --release -p bd-render --example exporter_album -- album.bdm sortie/album
```

Dans l'appli, la palette `Ctrl+K` propose aussi « Exporter l'album en PDF… ».

## Développement

```sh
cargo test --workspace     # tests du cœur, du stockage et de l'application
cargo clippy --workspace --all-targets
cargo deny check licenses  # aucune dépendance GPL : voir deny.toml
```

Les tests couvrent notamment : toute suite de commandes aléatoires s'annule et se rétablit à
l'identique et se rejoue depuis le journal (test de propriétés) ; un processus interrompu
brutalement (`abort`) ne perd aucune modification ; un second accès au même projet est refusé.

## Licence

Apache 2.0, voir [LICENSE](LICENSE). Les polices de `assets/fonts` (Inter pour l'interface,
Patrick Hand et Bangers pour le lettrage) sont sous licence SIL Open Font License 1.1 : voir
les fichiers `*-OFL.txt` à côté.
