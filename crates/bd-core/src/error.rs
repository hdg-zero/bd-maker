use thiserror::Error;

/// Erreurs du cœur. Les messages sont destinés à l'utilisateur, en français.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    #[error("{0} introuvable")]
    NotFound(&'static str),
    #[error("position {0} hors limites")]
    IndexOutOfRange(usize),
    #[error("identifiant déjà utilisé")]
    DuplicateId,
    #[error("le titre ne peut pas être vide")]
    EmptyTitle,
    #[error("texte trop long")]
    TextTooLong,
    #[error("position ou taille invalide (hors de la page ?)")]
    InvalidGeometry,
    #[error("référence d'image invalide")]
    InvalidImage,
    #[error("un projet garde au moins un chapitre")]
    LastChapter,
    #[error("ce personnage apparaît encore dans des cases ou des bulles")]
    CharacterInUse,
}
