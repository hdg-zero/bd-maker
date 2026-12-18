# Architecture

BD Maker est un espace de travail Cargo de cinq crates. Les dépendances vont toujours vers
le cœur : `bd-core` ne connaît ni l'interface, ni le disque, ni le réseau.

```text
                 ┌──────────┐
                 │  bd-app  │  interface iced (binaire `bd-maker`)
                 └────┬─────┘
        ┌─────────────┼──────────────┬────────────┐
        ▼             ▼              ▼            │
   ┌─────────┐  ┌───────────┐  ┌─────────┐        │
   │bd-store │  │ bd-render │  │  bd-ai  │        │
   └────┬────┘  └─────┬─────┘  └────┬────┘        │
        └─────────────┴──────┬──────┴─────────────┘
                             ▼
                        ┌─────────┐
                        │ bd-core │  modèle, commandes, annuler/rétablir
                        └─────────┘
```

| Crate | Rôle | Dépendances notables |
|---|---|---|
| `bd-core` | Modèle (projet → chapitres → planches → cases → bulles, personnages), commandes réversibles, éditeur annuler/rétablir, gabarits de planche, formes des bulles. | `serde`, `uuid` |
| `bd-store` | Fichier projet `.bdm` : journal des commandes, instantanés, versions nommées, images dédoublonnées, export « dossier ouvert ». | `rusqlite` (SQLite embarqué), `zstd`, `blake3` |
| `bd-render` | Rendu raster d'une planche ou d'une couverture (illustrations recadrées, cases, bulles, lettrage) et écriture du PDF. Partagé par l'aperçu et l'export. | `tiny-skia`, `ab_glyph`, `image` |
| `bd-ai` | Composition du prompt d'une case et appel d'OpenRouter pour la dessiner ; stockage de la clé. | `ureq`, `base64` |
| `bd-app` | Application iced 0.14 : thème, écran d'accueil, trois espaces, inspecteur, palette `Ctrl+K`, aperçu interactif. | `iced`, `rfd`, `tokio` |

## Principe : tout passe par une `Command`

Le document n'est modifiable qu'au travers de [`bd_core::Command`](../crates/bd-core/src/command.rs).

1. **Appliquer** une commande valide les invariants (titre non vide, cadre dans la page,
   références existantes…) puis modifie le document et **renvoie la commande inverse**.
   En cas d'erreur, le document est inchangé.
2. **Annuler/rétablir** : l'[`Editor`](../crates/bd-core/src/history.rs) empile les paires
   (commande, inverse). Les commandes qui portent sur le même champ (frappe, glisser) ont une
   *clé de fusion* et forment une seule étape tant que la saisie n'est pas scellée.
3. **Sauvegarde** : la même commande est ajoutée au journal du fichier `.bdm` dans sa propre
   transaction, dès que la commande est appliquée.
4. **Récupération** : rouvrir un projet charge le dernier instantané et rejoue le journal
   qui le suit ; on retrouve exactement le document.

Des tests de propriétés (`proptest`) vérifient que toute suite aléatoire de commandes
s'annule, se rétablit et se rejoue à l'identique.

## Rendu

`bd-render` produit un `tiny_skia::Pixmap` à une résolution donnée en pixels par millimètre.
L'aperçu de l'application et l'export PDF appellent la même fonction : ce qu'on voit est ce
qui est imprimé. Les formes des bulles (super-ellipse et queue courbe d'un seul tenant,
éclats, nuages…) sont calculées dans `bd_core::shape`, indépendamment du moteur de dessin,
pour pouvoir être réutilisées par un futur canvas vectoriel.

Le PDF est écrit à la main (PDF 1.4, une image JPEG pleine page par planche) : quelques
dizaines de lignes, aucune dépendance supplémentaire.

## IA

`bd-ai` envoie à OpenRouter une requête `chat/completions` avec `modalities: ["image"]` et
le rapport d'aspect le plus proche de la case parmi ceux acceptés par le modèle. L'appel est
bloquant et lancé hors du fil de l'interface. Les erreurs sont typées (`AiError`) et leur
message est affiché tel quel à l'utilisateur.

## Choix structurants

| Sujet | Choix | Raison |
|---|---|---|
| Langage | Rust, `unsafe` interdit (`forbid`) | Fiabilité d'un outil qui manipule le travail de l'utilisateur |
| Interface | iced 0.14 | 100 % Rust, rendu GPU, architecture Elm qui s'accorde aux commandes |
| Fichier projet | Un seul fichier SQLite, journal + instantanés | Sauvegarde continue sans perte, récupération après plantage, un fichier à partager |
| Licence | Apache 2.0, dépendances vérifiées par `cargo-deny` | Diffusion large, pas de copyleft fort |
| Textes de l'interface | Français, en dur | Provisoire : passage à Fluent prévu |

## Feuille de route

| Phase | Contenu | État |
|---|---|---|
| 1. Socle | Modèle, commandes, `.bdm`, shell de l'interface | Fait |
| 2. Planche et lettrage | Rendu, bulles, gabarits, export PDF ; canvas vectoriel (Vello) | Rendu fait, canvas à venir |
| 3. IA texte | Assistant scénario et découpage | À venir |
| 4. IA image et casting | Dessin des cases (fait), cohérence des personnages par images de référence | En cours |
| 5. Exports | PDF (fait), EPUB 3 mise en page fixe, CBZ | En cours |
| 6. Expérience grand public | Parcours guidé scénario → album, placement automatique des bulles | À venir |
| 7. Finition et distribution | i18n Fluent, paquets Linux, historique d'annulation persistant | À venir |
