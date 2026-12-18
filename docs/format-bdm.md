# Le fichier projet `.bdm`

Un projet BD Maker est **un seul fichier**, qui est une base SQLite 3. Toute la logique est
dans [`crates/bd-store/src/project.rs`](../crates/bd-store/src/project.rs).

## Identification et version

| Pragma | Valeur | Rôle |
|---|---|---|
| `application_id` | `0x42444D31` (« BDM1 ») | Reconnaître un fichier BD Maker |
| `user_version` | `FORMAT_VERSION` (actuellement `1`) | Version du schéma |

Un fichier dont `user_version` dépasse la version connue est refusé
(`StoreError::TooNew`) : une ancienne version de l'application n'écrit jamais dans un format
qu'elle ne comprend pas.

## Tables

| Table | Contenu |
|---|---|
| `meta(key, value)` | État de la session (`session` = `open` / `closed`), titre (pour l'écran d'accueil). |
| `journal(seq, at_ms, command)` | Chaque commande appliquée, en JSON (`{"op": "set_title", ...}`), une transaction par commande. |
| `snapshots(id, at_ms, journal_seq, kind, label, document)` | Document complet, JSON compressé zstd. `kind = 'auto'` (sauvegarde) ou `'version'` (version nommée). `journal_seq` = dernière commande incluse. |
| `images(hash, media_type, at_ms, bytes)` | Illustrations brutes (PNG, JPEG ou WebP), clé = empreinte BLAKE3. |

Toutes les tables sont `STRICT`.

## Cycle de vie

- **Ouverture** : verrou exclusif (`locking_mode = EXCLUSIVE`, WAL). Un second processus
  reçoit `StoreError::AlreadyOpen`. Si `meta.session` vaut encore `open`, la session
  précédente a été interrompue : l'ouverture le signale (`Opened::recovered`).
- **Lecture** : dernier instantané `auto`, puis rejeu des commandes du journal dont
  `seq > journal_seq`. Une commande qui ne s'applique plus est ignorée et comptée
  (`Opened::skipped`) au lieu de bloquer l'ouverture.
- **Écriture** : chaque commande est ajoutée au journal dès qu'elle est appliquée.
- **Instantané automatique** : au plus 30 s après une modification, ou au-delà de
  500 commandes. Les 10 derniers instantanés automatiques sont conservés ; le journal
  antérieur au plus ancien est purgé.
- **Fermeture** : instantané final, `wal_checkpoint(TRUNCATE)`, retour au mode `DELETE` :
  il ne reste qu'un fichier, sans `-wal` ni `-shm` à côté.

## Faire évoluer le format

La forme JSON des `Command` et du `Document` **est** le format : renommer un variant, un
champ ou changer une sérialisation casse la relecture des projets existants.

- Ajouter un champ : `#[serde(default)]` obligatoire, pas de changement de version.
- Toute autre modification : incrémenter `FORMAT_VERSION`, écrire la migration à
  l'ouverture, et ajouter un test qui ouvre un fichier de l'ancienne version.

## Export « dossier ouvert »

`bd_store::export_folder` écrit `projet.json` (document lisible) et
`images/<empreinte>.<ext>` : une forme adaptée à l'archivage ou au suivi dans Git.
