use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("un fichier existe déjà à cet emplacement")]
    AlreadyExists,
    #[error("ce projet est déjà ouvert dans une autre fenêtre")]
    AlreadyOpen,
    #[error("ce fichier n'est pas un projet BD Maker")]
    NotAProject,
    #[error("ce projet a été créé par une version plus récente de BD Maker (format {0})")]
    TooNew(u32),
    #[error("le projet est endommagé : {0}")]
    Corrupt(String),
    #[error("version introuvable")]
    VersionNotFound,
    #[error("format d'image non pris en charge (PNG, JPEG ou WebP attendu)")]
    UnsupportedImage,
    #[error(transparent)]
    Core(#[from] bd_core::CoreError),
    #[error("erreur de base de données : {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("erreur d'entrée/sortie : {0}")]
    Io(#[from] std::io::Error),
    #[error("erreur de sérialisation : {0}")]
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
