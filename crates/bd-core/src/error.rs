use thiserror::Error;

/// Erreurs du cœur. Les messages sont destinés à l'utilisateur, en français.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    /// L'élément visé (planche, case, bulle…) n'existe pas.
    #[error("{0} introuvable")]
    NotFound(&'static str),
    /// Position d'insertion au-delà de la fin de la liste.
    #[error("position {0} hors limites")]
    IndexOutOfRange(usize),
    /// Un élément de même identifiant existe déjà.
    #[error("identifiant déjà utilisé")]
    DuplicateId,
    /// Titre vide ou fait seulement d'espaces.
    #[error("le titre ne peut pas être vide")]
    EmptyTitle,
    /// Texte au-delà de [`crate::command::MAX_TITLE_LEN`] ou [`crate::command::MAX_TEXT_LEN`].
    #[error("texte trop long")]
    TextTooLong,
    /// Rectangle non fini, de taille nulle ou hors de la page.
    #[error("position ou taille invalide (hors de la page ?)")]
    InvalidGeometry,
    /// Calque d'image incohérent (empreinte ou recadrage invalide).
    #[error("référence d'image invalide")]
    InvalidImage,
    /// Suppression du dernier chapitre refusée.
    #[error("un projet garde au moins un chapitre")]
    LastChapter,
    /// Suppression d'un personnage encore référencé refusée.
    #[error("ce personnage apparaît encore dans des cases ou des bulles")]
    CharacterInUse,
}
