//! Identifiants stables des objets du document.
//!
//! Ce sont des UUID v7 : triables dans l'ordre de création, uniques même entre
//! deux projets, et sûrs à fusionner plus tard (copier-coller entre albums).

use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

macro_rules! define_id {
    ($(#[$doc:meta])* $name:ident, $prefix:literal) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            /// Crée un nouvel identifiant unique.
            #[allow(clippy::new_without_default)]
            pub fn new() -> Self {
                Self(Uuid::now_v7())
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!($prefix, "-{}"), &self.0.simple().to_string()[..8])
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }
    };
}

define_id!(
    /// Identifiant d'un chapitre.
    ChapterId,
    "chap"
);
define_id!(
    /// Identifiant d'une planche.
    PageId,
    "page"
);
define_id!(
    /// Identifiant d'une case.
    PanelId,
    "case"
);
define_id!(
    /// Identifiant d'une bulle ou d'un récitatif.
    BalloonId,
    "bulle"
);
define_id!(
    /// Identifiant d'un personnage.
    CharacterId,
    "perso"
);

/// Empreinte BLAKE3 (hexadécimale) d'une image stockée dans le projet.
///
/// Les images sont dédoublonnées par leur contenu : deux cases qui utilisent
/// la même illustration partagent la même empreinte.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ImageHash(pub String);

impl ImageHash {
    /// Vérifie que la chaîne ressemble à une empreinte BLAKE3 (64 caractères hexadécimaux).
    pub fn is_well_formed(&self) -> bool {
        self.0.len() == 64 && self.0.bytes().all(|b| b.is_ascii_hexdigit())
    }
}

impl fmt::Debug for ImageHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "img-{}", &self.0[..self.0.len().min(8)])
    }
}
