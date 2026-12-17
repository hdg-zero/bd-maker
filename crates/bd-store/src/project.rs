use crate::error::StoreError;
use crate::images::{self, ImageInfo};
use bd_core::{Command, Document, ImageHash, validate_document};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Extension des fichiers projet.
pub const FILE_EXTENSION: &str = "bdm";
/// Version du format de fichier écrit par cette version de l'application.
pub const FORMAT_VERSION: u32 = 1;
/// « BDM1 » : identifie un fichier BD Maker (`PRAGMA application_id`).
const APPLICATION_ID: i32 = 0x4244_4D31;
/// Nombre d'instantanés automatiques conservés.
const KEPT_AUTO_SNAPSHOTS: i64 = 10;

const SCHEMA: &str = "
CREATE TABLE meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;
CREATE TABLE journal (
    seq     INTEGER PRIMARY KEY AUTOINCREMENT,
    at_ms   INTEGER NOT NULL,
    command TEXT NOT NULL
) STRICT;
CREATE TABLE snapshots (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    at_ms       INTEGER NOT NULL,
    journal_seq INTEGER NOT NULL,
    kind        TEXT NOT NULL CHECK (kind IN ('auto', 'version')),
    label       TEXT NOT NULL DEFAULT '',
    document    BLOB NOT NULL
) STRICT;
CREATE TABLE images (
    hash       TEXT PRIMARY KEY,
    media_type TEXT NOT NULL,
    at_ms      INTEGER NOT NULL,
    bytes      BLOB NOT NULL
) STRICT;
";

/// Ce que l'ouverture d'un projet a trouvé.
#[derive(Debug)]
pub struct Opened {
    /// Le document reconstruit.
    pub document: Document,
    /// Vrai si la session précédente ne s'était pas fermée proprement (plantage,
    /// coupure) : le travail a été reconstruit depuis le journal.
    pub recovered: bool,
    /// Nombre de commandes rejouées depuis le dernier instantané.
    pub replayed: usize,
    /// Commandes du journal qui n'ont pas pu être rejouées (fichier abîmé) ; elles sont ignorées.
    pub skipped: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Nature d'un instantané.
pub enum VersionKind {
    /// Instantané automatique (sauvegarde auto).
    Auto,
    /// Version nommée, créée par l'utilisateur.
    Named,
}

/// Une entrée de l'historique des versions.
#[derive(Debug, Clone, PartialEq)]
pub struct VersionInfo {
    /// Identifiant, à passer à la restauration.
    pub id: i64,
    /// Automatique ou nommée.
    pub kind: VersionKind,
    /// Libellé affiché.
    pub label: String,
    /// Date de création, en millisecondes depuis l'époque Unix.
    pub at_ms: i64,
}

/// Quand écrire un instantané automatique.
#[derive(Debug, Clone, Copy)]
pub struct AutosavePolicy {
    /// Délai maximal entre une modification et l'instantané qui la contient.
    pub interval: Duration,
    /// Nombre de commandes au-delà duquel on écrit un instantané sans attendre.
    pub max_journal: usize,
}

impl Default for AutosavePolicy {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(30),
            max_journal: 500,
        }
    }
}

/// Un projet ouvert. Le fichier est verrouillé tant que la valeur existe.
pub struct ProjectFile {
    conn: Connection,
    path: PathBuf,
    /// Commandes journalisées depuis le dernier instantané.
    pending: usize,
    /// Moment de la première commande non couverte par un instantané.
    dirty_since: Option<Instant>,
    policy: AutosavePolicy,
}

impl std::fmt::Debug for ProjectFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjectFile")
            .field("path", &self.path)
            .field("pending", &self.pending)
            .finish_non_exhaustive()
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn encode(doc: &Document) -> Result<Vec<u8>, StoreError> {
    let json = serde_json::to_vec(doc)?;
    Ok(zstd::encode_all(json.as_slice(), 3)?)
}

fn decode(blob: &[u8]) -> Result<Document, StoreError> {
    let json = zstd::decode_all(blob).map_err(|e| StoreError::Corrupt(e.to_string()))?;
    serde_json::from_slice(&json).map_err(|e| StoreError::Corrupt(e.to_string()))
}

fn configure(conn: &Connection) -> Result<(), StoreError> {
    // Verrou exclusif : un seul processus à la fois sur un projet.
    conn.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(Duration::from_millis(200))?;
    Ok(())
}

impl ProjectFile {
    /// Crée un nouveau fichier projet contenant `doc`. Refuse d'écraser un fichier existant.
    ///
    /// # Errors
    ///
    /// [`StoreError::AlreadyExists`] si le chemin est pris, [`StoreError::Sql`] ou
    /// [`StoreError::Io`] si la création échoue.
    pub fn create(path: impl AsRef<Path>, doc: &Document) -> Result<Self, StoreError> {
        let path = path.as_ref().to_path_buf();
        validate_document(doc)?;
        if path.exists() {
            return Err(StoreError::AlreadyExists);
        }
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(StoreError::from_open)?;
        configure(&conn)?;
        let tx = conn.unchecked_transaction()?;
        tx.pragma_update(None, "application_id", APPLICATION_ID)?;
        tx.pragma_update(None, "user_version", FORMAT_VERSION)?;
        tx.execute_batch(SCHEMA)?;
        tx.execute(
            "INSERT INTO meta (key, value) VALUES ('created_at_ms', ?1), ('app_version', ?2), ('session', 'open')",
            params![now_ms().to_string(), env!("CARGO_PKG_VERSION")],
        )?;
        tx.execute(
            "INSERT INTO snapshots (at_ms, journal_seq, kind, label, document) VALUES (?1, 0, 'auto', '', ?2)",
            params![now_ms(), encode(doc)?],
        )?;
        tx.commit()?;
        let file = Self {
            conn,
            path,
            pending: 0,
            dirty_since: None,
            policy: AutosavePolicy::default(),
        };
        file.set_meta("title", &doc.meta.title)?;
        Ok(file)
    }

    /// Ouvre un projet existant et reconstruit son document.
    ///
    /// # Errors
    ///
    /// [`StoreError::AlreadyOpen`] si le fichier est verrouillé, [`StoreError::NotAProject`]
    /// si ce n'est pas un projet, [`StoreError::TooNew`] si son format est trop récent,
    /// [`StoreError::Corrupt`] ou [`StoreError::Core`] si son contenu est incohérent.
    pub fn open(path: impl AsRef<Path>) -> Result<(Self, Opened), StoreError> {
        let path = path.as_ref().to_path_buf();
        if !path.is_file() {
            return Err(StoreError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "fichier introuvable",
            )));
        }
        let conn = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(StoreError::from_open)?;
        let app_id: i32 = conn
            .pragma_query_value(None, "application_id", |r| r.get(0))
            .map_err(StoreError::from_open)?;
        if app_id != APPLICATION_ID {
            return Err(StoreError::NotAProject);
        }
        let version: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > FORMAT_VERSION {
            return Err(StoreError::TooNew(version));
        }
        configure(&conn).map_err(|e| match e {
            StoreError::Sql(err) => StoreError::from_open(err),
            other => other,
        })?;
        // Prend le verrou exclusif tout de suite (sinon il ne l'est qu'à la première écriture).
        conn.execute_batch("BEGIN IMMEDIATE; COMMIT;")
            .map_err(StoreError::from_open)?;

        let mut file = Self {
            conn,
            path,
            pending: 0,
            dirty_since: None,
            policy: AutosavePolicy::default(),
        };
        let recovered = file.meta("session")?.as_deref() == Some("open");
        let (snapshot_seq, blob): (i64, Vec<u8>) = file
            .conn
            .query_row(
                "SELECT journal_seq, document FROM snapshots WHERE kind = 'auto' ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| StoreError::Corrupt("aucun instantané".into()))?;
        let mut document = decode(&blob)?;
        validate_document(&document)?;

        let mut replayed = 0;
        let mut skipped = 0;
        {
            let mut stmt = file
                .conn
                .prepare("SELECT command FROM journal WHERE seq > ?1 ORDER BY seq")?;
            let rows = stmt.query_map([snapshot_seq], |r| r.get::<_, String>(0))?;
            for row in rows {
                let applied = serde_json::from_str::<Command>(&row?)
                    .map_err(|e| e.to_string())
                    .and_then(|cmd| cmd.apply(&mut document).map_err(|e| e.to_string()));
                match applied {
                    Ok(_) => replayed += 1,
                    Err(err) => {
                        tracing::warn!("commande du journal ignorée : {err}");
                        skipped += 1;
                    }
                }
            }
        }
        validate_document(&document)?;
        file.set_meta("session", "open")?;
        file.pending = replayed + skipped;
        if file.pending > 0 {
            file.dirty_since = Some(Instant::now());
        }
        Ok((
            file,
            Opened {
                document,
                recovered,
                replayed,
                skipped,
            },
        ))
    }

    /// Chemin du fichier projet.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Change la politique des instantanés automatiques.
    pub fn set_policy(&mut self, policy: AutosavePolicy) {
        self.policy = policy;
    }

    /// Ajoute au journal une commande qui vient d'être appliquée au document.
    /// L'écriture est immédiate : elle survit à un plantage de l'application.
    ///
    /// # Errors
    ///
    /// [`StoreError::Sql`] si l'écriture échoue (disque plein, fichier en lecture seule…).
    pub fn record(&mut self, command: &Command) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO journal (at_ms, command) VALUES (?1, ?2)",
            params![now_ms(), serde_json::to_string(command)?],
        )?;
        self.pending += 1;
        self.dirty_since.get_or_insert_with(Instant::now);
        Ok(())
    }

    /// Vrai s'il y a des modifications non couvertes par un instantané.
    pub fn is_dirty(&self) -> bool {
        self.pending > 0
    }

    /// Écrit un instantané automatique si la politique le demande. Renvoie vrai si c'est fait.
    ///
    /// # Errors
    ///
    /// Celles de [`ProjectFile::checkpoint`].
    pub fn autosave(&mut self, doc: &Document) -> Result<bool, StoreError> {
        let due = match self.dirty_since {
            Some(since) => {
                since.elapsed() >= self.policy.interval || self.pending >= self.policy.max_journal
            }
            None => false,
        };
        if due {
            self.checkpoint(doc)?;
        }
        Ok(due)
    }

    /// Écrit un instantané automatique du document et purge ce qui n'est plus utile.
    ///
    /// # Errors
    ///
    /// [`StoreError::Sql`] ou [`StoreError::Json`] si l'instantané ne peut être écrit.
    pub fn checkpoint(&mut self, doc: &Document) -> Result<(), StoreError> {
        self.write_snapshot(doc, "auto", "")?;
        self.prune()?;
        self.set_meta("title", &doc.meta.title)?;
        self.pending = 0;
        self.dirty_since = None;
        Ok(())
    }

    fn write_snapshot(
        &mut self,
        doc: &Document,
        kind: &str,
        label: &str,
    ) -> Result<i64, StoreError> {
        let blob = encode(doc)?;
        let tx = self.conn.transaction()?;
        let seq: i64 = tx.query_row("SELECT COALESCE(MAX(seq), 0) FROM journal", [], |r| {
            r.get(0)
        })?;
        tx.execute(
            "INSERT INTO snapshots (at_ms, journal_seq, kind, label, document) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![now_ms(), seq, kind, label, blob],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    fn prune(&mut self) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM snapshots WHERE kind = 'auto' AND id NOT IN
               (SELECT id FROM snapshots WHERE kind = 'auto' ORDER BY id DESC LIMIT ?1)",
            [KEPT_AUTO_SNAPSHOTS],
        )?;
        // Le journal antérieur au plus ancien instantané auto conservé ne sert plus à rien.
        tx.execute(
            "DELETE FROM journal WHERE seq <= (SELECT MIN(journal_seq) FROM snapshots WHERE kind = 'auto')",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Enregistre une version nommée (« Avant de changer la fin »…).
    ///
    /// # Errors
    ///
    /// [`StoreError::Sql`] ou [`StoreError::Json`] si l'instantané ne peut être écrit.
    pub fn save_version(&mut self, doc: &Document, label: &str) -> Result<i64, StoreError> {
        self.write_snapshot(doc, "version", label.trim())
    }

    /// Historique des versions, du plus récent au plus ancien.
    ///
    /// # Errors
    ///
    /// [`StoreError::Sql`] si la lecture échoue.
    pub fn versions(&self) -> Result<Vec<VersionInfo>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, kind, label, at_ms FROM snapshots ORDER BY id DESC")?;
        let rows = stmt.query_map([], |r| {
            Ok(VersionInfo {
                id: r.get(0)?,
                kind: if r.get::<_, String>(1)? == "version" {
                    VersionKind::Named
                } else {
                    VersionKind::Auto
                },
                label: r.get(2)?,
                at_ms: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Charge le document tel qu'il était dans une version donnée.
    ///
    /// # Errors
    ///
    /// [`StoreError::VersionNotFound`] si l'identifiant est inconnu, [`StoreError::Corrupt`]
    /// si l'instantané est illisible.
    pub fn load_version(&self, id: i64) -> Result<Document, StoreError> {
        let blob: Vec<u8> = self
            .conn
            .query_row("SELECT document FROM snapshots WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or(StoreError::VersionNotFound)?;
        decode(&blob)
    }

    /// Range une image dans le projet et renvoie son empreinte. Une image déjà présente
    /// n'est pas dupliquée.
    ///
    /// # Errors
    ///
    /// [`StoreError::UnsupportedImage`] si ce n'est ni du PNG, ni du JPEG, ni du WebP ;
    /// [`StoreError::Sql`] si l'écriture échoue.
    pub fn put_image(&mut self, bytes: &[u8]) -> Result<ImageHash, StoreError> {
        let media_type = images::sniff_media_type(bytes).ok_or(StoreError::UnsupportedImage)?;
        let hash = images::hash(bytes);
        self.conn.execute(
            "INSERT OR IGNORE INTO images (hash, media_type, at_ms, bytes) VALUES (?1, ?2, ?3, ?4)",
            params![hash.0, media_type, now_ms(), bytes],
        )?;
        Ok(hash)
    }

    /// Contenu brut d'une image, ou `None` si l'empreinte est inconnue.
    ///
    /// # Errors
    ///
    /// [`StoreError::Sql`] si la lecture échoue.
    pub fn image(&self, hash: &ImageHash) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT bytes FROM images WHERE hash = ?1", [&hash.0], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// Toutes les images rangées dans le projet, triées par empreinte.
    ///
    /// # Errors
    ///
    /// [`StoreError::Sql`] si la lecture échoue.
    pub fn images(&self) -> Result<Vec<ImageInfo>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT hash, media_type, length(bytes) FROM images ORDER BY hash")?;
        let rows = stmt.query_map([], |r| {
            Ok(ImageInfo {
                hash: ImageHash(r.get(0)?),
                media_type: r.get(1)?,
                size: r.get::<_, i64>(2)? as u64,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Supprime les images qui ne servent plus ni au document courant, ni à aucune
    /// version conservée. Renvoie le nombre d'images supprimées.
    ///
    /// # Errors
    ///
    /// [`StoreError::Sql`] si la lecture ou la suppression échoue.
    pub fn collect_garbage(&mut self, current: &Document) -> Result<usize, StoreError> {
        let mut used: std::collections::HashSet<ImageHash> =
            current.referenced_images().into_iter().collect();
        let blobs: Vec<Vec<u8>> = {
            let mut stmt = self.conn.prepare("SELECT document FROM snapshots")?;
            stmt.query_map([], |r| r.get(0))?
                .collect::<Result<_, _>>()?
        };
        for blob in blobs {
            used.extend(decode(&blob)?.referenced_images());
        }
        let all = self.images()?;
        let tx = self.conn.transaction()?;
        let mut removed = 0;
        for info in all.into_iter().filter(|i| !used.contains(&i.hash)) {
            removed += tx.execute("DELETE FROM images WHERE hash = ?1", [&info.hash.0])?;
        }
        tx.commit()?;
        Ok(removed)
    }

    /// Ferme proprement : instantané final, fichier compacté en un seul fichier
    /// (sans fichiers `-wal` à côté), session marquée comme fermée.
    ///
    /// # Errors
    ///
    /// [`StoreError::Sql`] ou [`StoreError::Json`] si l'instantané final ou le compactage échoue.
    pub fn close(mut self, doc: &Document) -> Result<(), StoreError> {
        if self.is_dirty() {
            self.checkpoint(doc)?;
        }
        self.set_meta("session", "closed")?;
        self.conn
            .pragma_update(None, "wal_checkpoint", "TRUNCATE")?;
        self.conn
            .pragma_update_and_check(None, "journal_mode", "DELETE", |_| Ok(()))?;
        Ok(())
    }

    fn meta(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    fn set_meta(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Titre du projet lu sans ouvrir le projet (pour la liste des projets récents).
    pub fn peek_title(path: impl AsRef<Path>) -> Option<String> {
        let conn = Connection::open_with_flags(
            path.as_ref(),
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .ok()?;
        conn.query_row("SELECT value FROM meta WHERE key = 'title'", [], |r| {
            r.get(0)
        })
        .ok()
    }
}
