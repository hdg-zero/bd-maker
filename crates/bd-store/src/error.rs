use thiserror::Error;

#[derive(Debug, Error)]
/// Erreurs du stockage. Les messages sont destinés à l'utilisateur, en français.
pub enum StoreError {
    #[error("un fichier existe déjà à cet emplacement")]
    /// Création refusée : le fichier existe déjà.
    AlreadyExists,
    #[error("ce projet est déjà ouvert dans une autre fenêtre")]
    /// Le fichier est verrouillé par une autre instance.
    AlreadyOpen,
    #[error("ce fichier n'est pas un projet BD Maker")]
    /// Le fichier n'est pas une base SQLite BD Maker.
    NotAProject,
    #[error("ce projet a été créé par une version plus récente de BD Maker (format {0})")]
    /// Version de format plus récente que celle que ce programme sait lire.
    TooNew(u32),
    #[error("le projet est endommagé : {0}")]
    /// Contenu incohérent (instantané illisible, métadonnées manquantes…).
    Corrupt(String),
    #[error("version introuvable")]
    /// Aucune version ne porte cet identifiant.
    VersionNotFound,
    #[error("format d'image non pris en charge (PNG, JPEG ou WebP attendu)")]
    /// Image dans un format non reconnu.
    UnsupportedImage,
    #[error(transparent)]
    /// Commande refusée par le cœur.
    Core(#[from] bd_core::CoreError),
    #[error("erreur de base de données : {0}")]
    /// Erreur SQLite.
    Sql(#[from] rusqlite::Error),
    #[error("erreur d'entrée/sortie : {0}")]
    /// Erreur d'entrée/sortie.
    Io(#[from] std::io::Error),
    #[error("erreur de sérialisation : {0}")]
    /// Erreur de (dé)sérialisation JSON du journal ou d'un instantané.
    Json(#[from] serde_json::Error),
}

impl StoreError {
    pub(crate) fn from_open(err: rusqlite::Error) -> Self {
        match err.sqlite_error_code() {
            Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked) => {
                StoreError::AlreadyOpen
            }
            Some(rusqlite::ErrorCode::NotADatabase) => StoreError::NotAProject,
            _ => StoreError::Sql(err),
        }
    }
}
