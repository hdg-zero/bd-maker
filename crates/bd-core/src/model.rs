//! Modèle de données : Projet → Chapitres → Planches → Cases → Bulles, plus les personnages.
//!
//! Le modèle ne se modifie qu'à travers des [`Command`](crate::Command) : c'est ce qui
//! donne l'annuler/rétablir, le journal rejouable et la sauvegarde incrémentale.

use crate::geometry::{PageFormat, Point, Rect};
use crate::ids::{BalloonId, ChapterId, CharacterId, ImageHash, PageId, PanelId};
use serde::{Deserialize, Serialize};

/// Le genre de projet choisi à la création ; il fixe le format et le gabarit de départ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProjectKind {
    /// Album franco-belge (planches de 9 à 12 cases).
    Album,
    /// Strip : une bande de 3 ou 4 cases.
    Strip,
    /// Histoire courte, quelques planches au format A4.
    ShortStory,
}

impl ProjectKind {
    /// Tous les genres, dans l'ordre de l'écran d'accueil.
    pub const ALL: [ProjectKind; 3] = [
        ProjectKind::Album,
        ProjectKind::Strip,
        ProjectKind::ShortStory,
    ];

    /// Format de page associé au genre.
    pub fn page_format(self) -> PageFormat {
        match self {
            ProjectKind::Album => PageFormat::ALBUM,
            ProjectKind::Strip => PageFormat::STRIP,
            ProjectKind::ShortStory => PageFormat::A4,
        }
    }

    /// Gabarit de la première planche d'un projet neuf.
    pub fn default_layout(self) -> crate::layout::LayoutTemplate {
        use crate::layout::LayoutTemplate;
        match self {
            ProjectKind::Album => LayoutTemplate::Grid9,
            ProjectKind::Strip => LayoutTemplate::Strip3,
            ProjectKind::ShortStory => LayoutTemplate::Grid6,
        }
    }
}

/// Informations générales du projet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectMeta {
    /// Titre du projet, non vide.
    pub title: String,
    /// Genre choisi à la création.
    pub kind: ProjectKind,
    /// Format des planches.
    pub format: PageFormat,
    /// Résumé de l'histoire (rempli à la main ou par l'assistant scénario).
    #[serde(default)]
    pub synopsis: String,
    /// Description du style graphique choisi (utilisée par l'IA image en phase 4).
    #[serde(default)]
    pub style: String,
    /// Langue principale de l'album (code BCP 47, « fr » par défaut).
    #[serde(default = "default_language")]
    pub language: String,
}

fn default_language() -> String {
    "fr".to_owned()
}

/// Le document complet d'un projet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    /// Informations générales.
    pub meta: ProjectMeta,
    /// Chapitres, dans l'ordre de lecture ; il y en a toujours au moins un.
    pub chapters: Vec<Chapter>,
    /// Distribution (casting) du projet.
    pub characters: Vec<Character>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
/// Un chapitre : une suite de planches.
pub struct Chapter {
    /// Identifiant stable.
    pub id: ChapterId,
    /// Titre du chapitre.
    pub title: String,
    /// Planches, dans l'ordre de lecture.
    pub pages: Vec<Page>,
}

/// Une planche.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page {
    /// Identifiant stable.
    pub id: PageId,
    /// Script de la planche (texte libre de l'auteur, découpé en cases par la suite).
    #[serde(default)]
    pub script: String,
    /// Cases, dans l'ordre de lecture.
    pub panels: Vec<Panel>,
}

/// Une case de la planche.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    /// Identifiant stable.
    pub id: PanelId,
    /// Cadre de la case sur la page, en mm.
    pub frame: Rect,
    /// Extrait du script qui correspond à cette case (description de l'action).
    #[serde(default)]
    pub script: String,
    /// Personnages présents dans la case.
    #[serde(default)]
    pub characters: Vec<CharacterId>,
    /// Calque image (illustration générée ou importée).
    #[serde(default)]
    pub image: Option<ImageLayer>,
    /// Calque des bulles et récitatifs, dans l'ordre d'affichage (le dernier au-dessus).
    #[serde(default)]
    pub balloons: Vec<Balloon>,
}

impl Panel {
    /// Une case vide (sans texte, image ni bulle) au cadre donné.
    pub fn new(frame: Rect) -> Self {
        Self {
            id: PanelId::new(),
            frame,
            script: String::new(),
            characters: Vec::new(),
            image: None,
            balloons: Vec::new(),
        }
    }
}

/// L'illustration d'une case, avec son cadrage dans la case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageLayer {
    /// Empreinte BLAKE3 de l'image, rangée dans le fichier projet.
    pub image: ImageHash,
    /// Décalage de l'image par rapport au coin de la case, en mm.
    #[serde(default)]
    pub offset: Point,
    /// Zoom appliqué à l'image (1 = l'image remplit la case).
    #[serde(default = "one")]
    pub scale: f32,
}

fn one() -> f32 {
    1.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
/// Le type d'une bulle : il fixe sa forme, sa queue et sa police.
pub enum BalloonKind {
    /// Bulle de parole.
    Speech,
    /// Bulle de pensée (nuage).
    Thought,
    /// Cri (contour en éclat).
    Shout,
    /// Chuchotement (contour pointillé).
    Whisper,
    /// Récitatif (cartouche rectangulaire, voix du narrateur).
    Caption,
    /// Onomatopée : lettres dessinées dans l'image, sans bulle (« BLAM ! »).
    Sfx,
    /// Bulle carrée à coins arrondis, queue droite (style « ligne claire » moderne).
    Boxed,
    /// Voix électrique (téléphone, radio, robot, écran) : queue en éclair.
    Radio,
    /// Voix faible ou apeurée : contour tremblé, trait fin.
    Shaky,
    /// Voix glaciale : fond bleuté, stalactites sous la bulle.
    Icy,
    /// Voix de monstre ou possédée : bulle noire dégoulinante, lettres blanches.
    Monster,
}

impl BalloonKind {
    /// Tous les types, dans l'ordre où l'interface les propose.
    pub const ALL: [BalloonKind; 11] = [
        BalloonKind::Speech,
        BalloonKind::Shout,
        BalloonKind::Thought,
        BalloonKind::Whisper,
        BalloonKind::Boxed,
        BalloonKind::Radio,
        BalloonKind::Shaky,
        BalloonKind::Icy,
        BalloonKind::Monster,
        BalloonKind::Caption,
        BalloonKind::Sfx,
    ];

    /// Vrai si la bulle a une queue vers le personnage.
    pub fn has_tail(self) -> bool {
        !matches!(self, BalloonKind::Caption | BalloonKind::Sfx)
    }
}

/// Une bulle ou un récitatif. Le texte reste du vrai texte, jamais incrusté dans l'image.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Balloon {
    /// Identifiant stable.
    pub id: BalloonId,
    /// Type de bulle.
    pub kind: BalloonKind,
    /// Position et taille de la bulle, en mm sur la page.
    pub frame: Rect,
    /// Pointe de la queue, en mm sur la page (aucune pour un récitatif).
    #[serde(default)]
    pub tail: Option<Point>,
    /// Texte lettré dans la bulle.
    pub text: String,
    /// Personnage qui parle.
    #[serde(default)]
    pub speaker: Option<CharacterId>,
    /// Inclinaison en degrés (onomatopées), dans le sens horaire.
    #[serde(default)]
    pub angle: f32,
    /// Couleur des lettres pour une onomatopée, couleur du fond pour une bulle ;
    /// couleur par défaut du type si absente.
    #[serde(default)]
    pub color: Option<[u8; 3]>,
}

/// Un personnage du casting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Character {
    /// Identifiant stable.
    pub id: CharacterId,
    /// Nom affiché et utilisé dans les prompts.
    pub name: String,
    /// Description physique et caractère (utilisée dans les prompts).
    #[serde(default)]
    pub description: String,
    /// Image de référence validée (feuille de modèle).
    #[serde(default)]
    pub reference_image: Option<ImageHash>,
}

impl Character {
    /// Un personnage sans description ni image de référence.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: CharacterId::new(),
            name: name.into(),
            description: String::new(),
            reference_image: None,
        }
    }
}

/// Position d'une planche dans le document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageLocation {
    /// Index du chapitre.
    pub chapter: usize,
    /// Index de la planche dans son chapitre.
    pub page: usize,
}

impl Document {
    /// Crée un projet vide prêt à l'emploi : un chapitre, une planche découpée selon le
    /// gabarit par défaut du genre choisi.
    pub fn new(title: impl Into<String>, kind: ProjectKind) -> Self {
        let format = kind.page_format();
        let page = Page::with_layout(&format, kind.default_layout());
        Self {
            meta: ProjectMeta {
                title: title.into(),
                kind,
                format,
                synopsis: String::new(),
                style: String::new(),
                language: default_language(),
            },
            chapters: vec![Chapter {
                id: ChapterId::new(),
                title: "Chapitre 1".to_owned(),
                pages: vec![page],
            }],
            characters: Vec::new(),
        }
    }

    /// Toutes les planches, dans l'ordre de lecture.
    pub fn pages(&self) -> impl Iterator<Item = &Page> {
        self.chapters.iter().flat_map(|c| c.pages.iter())
    }

    /// Nombre total de planches.
    pub fn page_count(&self) -> usize {
        self.chapters.iter().map(|c| c.pages.len()).sum()
    }

    /// Chapitre d'identifiant donné.
    pub fn chapter(&self, id: ChapterId) -> Option<&Chapter> {
        self.chapters.iter().find(|c| c.id == id)
    }

    /// Index du chapitre d'identifiant donné.
    pub fn chapter_index(&self, id: ChapterId) -> Option<usize> {
        self.chapters.iter().position(|c| c.id == id)
    }

    /// Position (chapitre, planche) d'une planche.
    pub fn locate_page(&self, id: PageId) -> Option<PageLocation> {
        self.chapters.iter().enumerate().find_map(|(ci, c)| {
            c.pages
                .iter()
                .position(|p| p.id == id)
                .map(|pi| PageLocation {
                    chapter: ci,
                    page: pi,
                })
        })
    }

    /// Planche d'identifiant donné.
    pub fn page(&self, id: PageId) -> Option<&Page> {
        self.locate_page(id)
            .map(|l| &self.chapters[l.chapter].pages[l.page])
    }

    pub(crate) fn page_mut(&mut self, id: PageId) -> Option<&mut Page> {
        self.locate_page(id)
            .map(|l| &mut self.chapters[l.chapter].pages[l.page])
    }

    /// Numéro de la planche dans l'album (à partir de 1).
    pub fn page_number(&self, id: PageId) -> Option<usize> {
        self.pages().position(|p| p.id == id).map(|i| i + 1)
    }

    /// Retrouve une case : (planche, index de la case).
    pub fn locate_panel(&self, id: PanelId) -> Option<(PageId, usize)> {
        self.pages()
            .find_map(|p| p.panels.iter().position(|c| c.id == id).map(|i| (p.id, i)))
    }

    /// Case d'identifiant donné.
    pub fn panel(&self, id: PanelId) -> Option<&Panel> {
        self.pages()
            .flat_map(|p| p.panels.iter())
            .find(|c| c.id == id)
    }

    pub(crate) fn panel_mut(&mut self, id: PanelId) -> Option<&mut Panel> {
        self.chapters
            .iter_mut()
            .flat_map(|c| c.pages.iter_mut())
            .flat_map(|p| p.panels.iter_mut())
            .find(|c| c.id == id)
    }

    /// Retrouve une bulle : (case, index de la bulle).
    pub fn locate_balloon(&self, id: BalloonId) -> Option<(PanelId, usize)> {
        self.pages().flat_map(|p| p.panels.iter()).find_map(|c| {
            c.balloons
                .iter()
                .position(|b| b.id == id)
                .map(|i| (c.id, i))
        })
    }

    /// Bulle d'identifiant donné.
    pub fn balloon(&self, id: BalloonId) -> Option<&Balloon> {
        self.locate_balloon(id)
            .and_then(|(panel, i)| self.panel(panel).map(|p| &p.balloons[i]))
    }

    /// Personnage d'identifiant donné.
    pub fn character(&self, id: CharacterId) -> Option<&Character> {
        self.characters.iter().find(|c| c.id == id)
    }

    /// Les empreintes de toutes les images utilisées (pour le ramasse-miettes du stockage).
    pub fn referenced_images(&self) -> Vec<ImageHash> {
        let mut out: Vec<ImageHash> = self
            .pages()
            .flat_map(|p| p.panels.iter())
            .filter_map(|c| c.image.as_ref().map(|i| i.image.clone()))
            .chain(
                self.characters
                    .iter()
                    .filter_map(|c| c.reference_image.clone()),
            )
            .collect();
        out.sort();
        out.dedup();
        out
    }
}

impl Page {
    /// Une planche neuve découpée selon un gabarit.
    pub fn with_layout(format: &PageFormat, layout: crate::layout::LayoutTemplate) -> Self {
        Self {
            id: PageId::new(),
            script: String::new(),
            panels: layout.frames(format).into_iter().map(Panel::new).collect(),
        }
    }
}
