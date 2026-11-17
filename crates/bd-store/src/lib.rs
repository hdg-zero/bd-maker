//! # bd-store
//!
//! Lecture et écriture du fichier projet `.bdm`.
//!
//! Un projet est **un seul fichier**, qui est une base SQLite :
//!
//! - `journal` : chaque commande appliquée au document y est ajoutée immédiatement,
//!   dans sa propre transaction. Un plantage ne perd donc rien de ce qui a été fait.
//! - `snapshots` : des instantanés compressés du document complet. Les instantanés
//!   « auto » bornent le temps de rechargement ; les instantanés « version » forment
//!   l'historique des versions visible par l'utilisateur.
//! - `images` : les illustrations, rangées par empreinte BLAKE3 (dédoublonnées).
//! - `meta` : version du format, état de la session.
//!
//! Ouvrir un projet = charger le dernier instantané puis rejouer le journal qui suit.
//! Si la session précédente ne s'est pas fermée proprement, [`Opened::recovered`] le
//! signale pour que l'interface puisse rassurer l'utilisateur.

mod error;
mod folder;
mod images;
mod project;

pub use error::StoreError;
pub use folder::export_folder;
pub use images::{ImageInfo, sniff_media_type};
pub use project::{
    AutosavePolicy, FILE_EXTENSION, FORMAT_VERSION, Opened, ProjectFile, VersionInfo, VersionKind,
};
