//! # bd-core
//!
//! Le cœur métier de BD Maker : le modèle de données d'un album (projet, chapitres,
//! planches, cases, bulles, personnages), les commandes qui le modifient et
//! l'historique annuler/rétablir. Aucune dépendance à l'interface ni au réseau.

pub mod command;
/// Erreurs du cœur.
pub mod error;
pub mod geometry;
pub mod history;
pub mod ids;
pub mod layout;
pub mod model;
pub mod shape;

pub use command::{Command, validate_document};
pub use error::CoreError;
pub use geometry::{PageFormat, Point, Rect};
pub use history::Editor;
pub use ids::{BalloonId, ChapterId, CharacterId, ImageHash, PageId, PanelId};
pub use layout::LayoutTemplate;
pub use model::{
    Balloon, BalloonKind, Chapter, Character, Document, ImageLayer, Page, Panel, ProjectKind,
    ProjectMeta,
};
pub use shape::{BalloonShape, Seg, balloon_shape, balloon_size_for_text};
