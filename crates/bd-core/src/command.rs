//! Les commandes : seule façon de modifier un [`Document`].
//!
//! Chaque commande appliquée renvoie sa commande inverse. C'est la base de
//! l'annuler/rétablir ([`crate::Editor`]) et du journal rejouable du fichier projet :
//! rejouer dans l'ordre les commandes enregistrées reconstruit exactement le document.

use crate::error::CoreError;
use crate::geometry::Rect;
use crate::ids::{BalloonId, ChapterId, CharacterId, PageId, PanelId};
use crate::layout::LayoutTemplate;
use crate::model::{Balloon, Chapter, Character, Document, ImageLayer, Page, Panel};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Longueur maximale d'un titre (en caractères).
pub const MAX_TITLE_LEN: usize = 200;
/// Longueur maximale d'un texte libre (script, description), en caractères.
pub const MAX_TEXT_LEN: usize = 200_000;

/// Une modification élémentaire et réversible du [`Document`].
///
/// La forme sérialisée (`{"op": "set_title", ...}`) est celle du journal du fichier
/// `.bdm` : renommer un variant ou un champ casse la relecture des projets existants.
/// Les positions (`index`) sont des indices d'insertion dans la liste parente ;
/// `index == len` ajoute en fin de liste.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Command {
    /// Renomme le projet.
    SetTitle {
        /// Nouveau titre, non vide, au plus [`MAX_TITLE_LEN`] caractères.
        title: String,
    },
    /// Remplace le synopsis du projet.
    SetSynopsis {
        /// Nouveau synopsis, au plus [`MAX_TEXT_LEN`] caractères.
        synopsis: String,
    },
    /// Remplace la consigne de style graphique transmise à l'IA d'image.
    SetStyle {
        /// Nouvelle consigne, au plus [`MAX_TEXT_LEN`] caractères.
        style: String,
    },

    /// Insère un chapitre.
    AddChapter {
        /// Position d'insertion parmi les chapitres.
        index: usize,
        /// Chapitre à insérer, avec ses planches.
        chapter: Chapter,
    },
    /// Supprime un chapitre et ses planches ; refusé s'il s'agit du dernier.
    RemoveChapter {
        /// Chapitre à supprimer.
        id: ChapterId,
    },
    /// Renomme un chapitre.
    RenameChapter {
        /// Chapitre visé.
        id: ChapterId,
        /// Nouveau titre.
        title: String,
    },

    /// Insère une planche dans un chapitre.
    AddPage {
        /// Chapitre qui reçoit la planche.
        chapter: ChapterId,
        /// Position d'insertion dans le chapitre.
        index: usize,
        /// Planche à insérer, avec ses cases.
        page: Page,
    },
    /// Supprime une planche et ses cases.
    RemovePage {
        /// Planche à supprimer.
        id: PageId,
    },
    /// Déplace une planche, éventuellement vers un autre chapitre.
    MovePage {
        /// Planche à déplacer.
        id: PageId,
        /// Chapitre de destination.
        chapter: ChapterId,
        /// Position dans le chapitre de destination, planche retirée.
        index: usize,
    },
    /// Remplace le script (texte narratif) d'une planche.
    SetPageScript {
        /// Planche visée.
        id: PageId,
        /// Nouveau script.
        script: String,
    },

    /// Insère une case dans une planche.
    AddPanel {
        /// Planche qui reçoit la case.
        page: PageId,
        /// Position d'insertion (ordre de lecture).
        index: usize,
        /// Case à insérer, avec ses bulles.
        panel: Panel,
    },
    /// Supprime une case et ses bulles.
    RemovePanel {
        /// Case à supprimer.
        id: PanelId,
    },
    /// Déplace ou redimensionne une case ; le cadre doit rester dans la page.
    SetPanelFrame {
        /// Case visée.
        id: PanelId,
        /// Nouveau cadre, en mm depuis le coin haut gauche de la page.
        frame: Rect,
    },
    /// Remplace la description d'une case (ce que l'IA doit dessiner).
    SetPanelScript {
        /// Case visée.
        id: PanelId,
        /// Nouvelle description.
        script: String,
    },
    /// Remplace la liste des personnages présents dans une case.
    SetPanelCharacters {
        /// Case visée.
        id: PanelId,
        /// Personnages présents ; chacun doit exister dans le projet.
        characters: Vec<CharacterId>,
    },
    /// Pose, remplace ou retire l'illustration d'une case.
    SetPanelImage {
        /// Case visée.
        id: PanelId,
        /// Nouvelle illustration, ou `None` pour vider la case.
        image: Option<ImageLayer>,
    },

    /// Insère une bulle dans une case.
    AddBalloon {
        /// Case qui reçoit la bulle.
        panel: PanelId,
        /// Position d'insertion (ordre de lecture des bulles).
        index: usize,
        /// Bulle à insérer.
        balloon: Balloon,
    },
    /// Supprime une bulle.
    RemoveBalloon {
        /// Bulle à supprimer.
        id: BalloonId,
    },
    /// Remplace la bulle de même identifiant.
    UpdateBalloon {
        /// Nouvel état complet de la bulle.
        balloon: Balloon,
    },

    /// Insère un personnage dans la distribution.
    AddCharacter {
        /// Position d'insertion dans la liste des personnages.
        index: usize,
        /// Personnage à insérer.
        character: Character,
    },
    /// Échoue si le personnage est encore utilisé ; voir [`Command::remove_character`].
    RemoveCharacter {
        /// Personnage à supprimer.
        id: CharacterId,
    },
    /// Remplace le personnage de même identifiant.
    UpdateCharacter {
        /// Nouvel état complet du personnage.
        character: Character,
    },

    /// Plusieurs commandes appliquées d'un bloc : tout passe ou rien ne change.
    Batch {
        /// Libellé affiché dans « Annuler … » / « Rétablir … ».
        label: String,
        /// Commandes appliquées dans l'ordre.
        commands: Vec<Command>,
    },
}

/// Clé qui permet de fusionner des modifications successives du même champ
/// (frappe au clavier, déplacement à la souris) en une seule étape d'annulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CoalesceKey {
    field: &'static str,
    target: Uuid,
}

impl Command {
    /// Libellé court, en français, pour les menus « Annuler … » / « Rétablir … ».
    pub fn label(&self) -> String {
        use Command::{
            AddBalloon, AddChapter, AddCharacter, AddPage, AddPanel, Batch, MovePage,
            RemoveBalloon, RemoveChapter, RemoveCharacter, RemovePage, RemovePanel, RenameChapter,
            SetPageScript, SetPanelCharacters, SetPanelFrame, SetPanelImage, SetPanelScript,
            SetStyle, SetSynopsis, SetTitle, UpdateBalloon, UpdateCharacter,
        };
        match self {
            SetTitle { .. } => "renommer le projet".into(),
            SetSynopsis { .. } => "modifier le synopsis".into(),
            SetStyle { .. } => "changer le style".into(),
            AddChapter { .. } => "ajouter un chapitre".into(),
            RemoveChapter { .. } => "supprimer un chapitre".into(),
            RenameChapter { .. } => "renommer le chapitre".into(),
            AddPage { .. } => "ajouter une planche".into(),
            RemovePage { .. } => "supprimer une planche".into(),
            MovePage { .. } => "déplacer une planche".into(),
            SetPageScript { .. } => "modifier le script".into(),
            AddPanel { .. } => "ajouter une case".into(),
            RemovePanel { .. } => "supprimer une case".into(),
            SetPanelFrame { .. } => "redimensionner la case".into(),
            SetPanelScript { .. } => "modifier la description de case".into(),
            SetPanelCharacters { .. } => "changer les personnages de la case".into(),
            SetPanelImage { .. } => "changer l'image".into(),
            AddBalloon { .. } => "ajouter une bulle".into(),
            RemoveBalloon { .. } => "supprimer une bulle".into(),
            UpdateBalloon { .. } => "modifier la bulle".into(),
            AddCharacter { .. } => "ajouter un personnage".into(),
            RemoveCharacter { .. } => "supprimer un personnage".into(),
            UpdateCharacter { .. } => "modifier le personnage".into(),
            Batch { label, .. } => label.clone(),
        }
    }

    /// Clé de fusion : deux commandes successives de même clé forment une seule étape
    /// d'annulation (frappe au clavier, glisser à la souris). `None` si la commande ne
    /// se fusionne jamais.
    pub fn coalesce_key(&self) -> Option<CoalesceKey> {
        use Command::{
            RenameChapter, SetPageScript, SetPanelFrame, SetPanelScript, SetStyle, SetSynopsis,
            SetTitle, UpdateBalloon, UpdateCharacter,
        };
        const NIL: Uuid = Uuid::nil();
        let (field, target) = match self {
            SetTitle { .. } => ("title", NIL),
            SetSynopsis { .. } => ("synopsis", NIL),
            SetStyle { .. } => ("style", NIL),
            RenameChapter { id, .. } => ("chapter_title", id.0),
            SetPageScript { id, .. } => ("page_script", id.0),
            SetPanelFrame { id, .. } => ("panel_frame", id.0),
            SetPanelScript { id, .. } => ("panel_script", id.0),
            UpdateBalloon { balloon } => ("balloon", balloon.id.0),
            UpdateCharacter { character } => ("character", character.id.0),
            _ => return None,
        };
        Some(CoalesceKey { field, target })
    }

    /// Applique la commande et renvoie la commande inverse.
    /// En cas d'erreur, le document est laissé inchangé.
    ///
    /// # Errors
    ///
    /// [`CoreError`] si la cible est introuvable, si une position est hors limites ou si la
    /// valeur viole un invariant du modèle (titre vide, texte trop long, cadre hors page…).
    ///
    /// # Panics
    ///
    /// Jamais en pratique : les `expect` internes portent sur des éléments dont l'existence
    /// vient d'être vérifiée, ou sur l'inverse d'une commande qui vient de réussir.
    pub fn apply(self, doc: &mut Document) -> Result<Command, CoreError> {
        use Command::{
            AddBalloon, AddChapter, AddCharacter, AddPage, AddPanel, Batch, MovePage,
            RemoveBalloon, RemoveChapter, RemoveCharacter, RemovePage, RemovePanel, RenameChapter,
            SetPageScript, SetPanelCharacters, SetPanelFrame, SetPanelImage, SetPanelScript,
            SetStyle, SetSynopsis, SetTitle, UpdateBalloon, UpdateCharacter,
        };
        Ok(match self {
            SetTitle { title } => {
                let title = check_title(&title)?;
                SetTitle {
                    title: std::mem::replace(&mut doc.meta.title, title),
                }
            }
            SetSynopsis { synopsis } => SetSynopsis {
                synopsis: std::mem::replace(&mut doc.meta.synopsis, check_text(synopsis)?),
            },
            SetStyle { style } => SetStyle {
                style: std::mem::replace(&mut doc.meta.style, check_text(style)?),
            },

            AddChapter { index, chapter } => {
                if index > doc.chapters.len() {
                    return Err(CoreError::IndexOutOfRange(index));
                }
                check_title(&chapter.title)?;
                let mut ids = IdSet::of(doc);
                ids.insert(chapter.id.0)?;
                for page in &chapter.pages {
                    validate_page(doc, page, &mut ids)?;
                }
                let id = chapter.id;
                doc.chapters.insert(index, chapter);
                RemoveChapter { id }
            }
            RemoveChapter { id } => {
                let index = doc
                    .chapter_index(id)
                    .ok_or(CoreError::NotFound("chapitre"))?;
                if doc.chapters.len() == 1 {
                    return Err(CoreError::LastChapter);
                }
                let chapter = doc.chapters.remove(index);
                AddChapter { index, chapter }
            }
            RenameChapter { id, title } => {
                let title = check_title(&title)?;
                let index = doc
                    .chapter_index(id)
                    .ok_or(CoreError::NotFound("chapitre"))?;
                RenameChapter {
                    id,
                    title: std::mem::replace(&mut doc.chapters[index].title, title),
                }
            }

            AddPage {
                chapter,
                index,
                page,
            } => {
                let ci = doc
                    .chapter_index(chapter)
                    .ok_or(CoreError::NotFound("chapitre"))?;
                if index > doc.chapters[ci].pages.len() {
                    return Err(CoreError::IndexOutOfRange(index));
                }
                validate_page(doc, &page, &mut IdSet::of(doc))?;
                let id = page.id;
                doc.chapters[ci].pages.insert(index, page);
                RemovePage { id }
            }
            RemovePage { id } => {
                let loc = doc.locate_page(id).ok_or(CoreError::NotFound("planche"))?;
                let chapter = doc.chapters[loc.chapter].id;
                let page = doc.chapters[loc.chapter].pages.remove(loc.page);
                AddPage {
                    chapter,
                    index: loc.page,
                    page,
                }
            }
            MovePage { id, chapter, index } => {
                let from = doc.locate_page(id).ok_or(CoreError::NotFound("planche"))?;
                let to_ci = doc
                    .chapter_index(chapter)
                    .ok_or(CoreError::NotFound("chapitre"))?;
                let max = doc.chapters[to_ci].pages.len() - usize::from(to_ci == from.chapter);
                if index > max {
                    return Err(CoreError::IndexOutOfRange(index));
                }
                let old_chapter = doc.chapters[from.chapter].id;
                let page = doc.chapters[from.chapter].pages.remove(from.page);
                doc.chapters[to_ci].pages.insert(index, page);
                MovePage {
                    id,
                    chapter: old_chapter,
                    index: from.page,
                }
            }
            SetPageScript { id, script } => {
                let script = check_text(script)?;
                let page = doc.page_mut(id).ok_or(CoreError::NotFound("planche"))?;
                SetPageScript {
                    id,
                    script: std::mem::replace(&mut page.script, script),
                }
            }

            AddPanel { page, index, panel } => {
                let len = doc
                    .page(page)
                    .ok_or(CoreError::NotFound("planche"))?
                    .panels
                    .len();
                if index > len {
                    return Err(CoreError::IndexOutOfRange(index));
                }
                validate_panel(doc, &panel, &mut IdSet::of(doc))?;
                let id = panel.id;
                doc.page_mut(page)
                    .expect("planche vérifiée ci-dessus")
                    .panels
                    .insert(index, panel);
                RemovePanel { id }
            }
            RemovePanel { id } => {
                let (page, index) = doc.locate_panel(id).ok_or(CoreError::NotFound("case"))?;
                let panel = doc
                    .page_mut(page)
                    .expect("planche trouvée ci-dessus")
                    .panels
                    .remove(index);
                AddPanel { page, index, panel }
            }
            SetPanelFrame { id, frame } => {
                check_frame(doc, &frame)?;
                let panel = doc.panel_mut(id).ok_or(CoreError::NotFound("case"))?;
                SetPanelFrame {
                    id,
                    frame: std::mem::replace(&mut panel.frame, frame),
                }
            }
            SetPanelScript { id, script } => {
                let script = check_text(script)?;
                let panel = doc.panel_mut(id).ok_or(CoreError::NotFound("case"))?;
                SetPanelScript {
                    id,
                    script: std::mem::replace(&mut panel.script, script),
                }
            }
            SetPanelCharacters { id, characters } => {
                check_characters(doc, &characters)?;
                let panel = doc.panel_mut(id).ok_or(CoreError::NotFound("case"))?;
                SetPanelCharacters {
                    id,
                    characters: std::mem::replace(&mut panel.characters, characters),
                }
            }
            SetPanelImage { id, image } => {
                if let Some(image) = &image {
                    check_image(image)?;
                }
                let panel = doc.panel_mut(id).ok_or(CoreError::NotFound("case"))?;
                SetPanelImage {
                    id,
                    image: std::mem::replace(&mut panel.image, image),
                }
            }

            AddBalloon {
                panel,
                index,
                balloon,
            } => {
                let len = doc
                    .panel(panel)
                    .ok_or(CoreError::NotFound("case"))?
                    .balloons
                    .len();
                if index > len {
                    return Err(CoreError::IndexOutOfRange(index));
                }
                let mut ids = IdSet::of(doc);
                validate_balloon(doc, &balloon, &mut ids)?;
                let id = balloon.id;
                doc.panel_mut(panel)
                    .expect("case vérifiée ci-dessus")
                    .balloons
                    .insert(index, balloon);
                RemoveBalloon { id }
            }
            RemoveBalloon { id } => {
                let (panel, index) = doc.locate_balloon(id).ok_or(CoreError::NotFound("bulle"))?;
                let balloon = doc
                    .panel_mut(panel)
                    .expect("case trouvée ci-dessus")
                    .balloons
                    .remove(index);
                AddBalloon {
                    panel,
                    index,
                    balloon,
                }
            }
            UpdateBalloon { balloon } => {
                let (panel, index) = doc
                    .locate_balloon(balloon.id)
                    .ok_or(CoreError::NotFound("bulle"))?;
                check_balloon_fields(doc, &balloon)?;
                let slot = &mut doc
                    .panel_mut(panel)
                    .expect("case trouvée ci-dessus")
                    .balloons[index];
                UpdateBalloon {
                    balloon: std::mem::replace(slot, balloon),
                }
            }

            AddCharacter { index, character } => {
                if index > doc.characters.len() {
                    return Err(CoreError::IndexOutOfRange(index));
                }
                IdSet::of(doc).insert(character.id.0)?;
                check_character_fields(&character)?;
                let id = character.id;
                doc.characters.insert(index, character);
                RemoveCharacter { id }
            }
            RemoveCharacter { id } => {
                let index = doc
                    .characters
                    .iter()
                    .position(|c| c.id == id)
                    .ok_or(CoreError::NotFound("personnage"))?;
                if character_is_used(doc, id) {
                    return Err(CoreError::CharacterInUse);
                }
                let character = doc.characters.remove(index);
                AddCharacter { index, character }
            }
            UpdateCharacter { character } => {
                check_character_fields(&character)?;
                let slot = doc
                    .characters
                    .iter_mut()
                    .find(|c| c.id == character.id)
                    .ok_or(CoreError::NotFound("personnage"))?;
                UpdateCharacter {
                    character: std::mem::replace(slot, character),
                }
            }

            Batch { label, commands } => {
                let mut inverses = Vec::with_capacity(commands.len());
                for command in commands {
                    match command.apply(doc) {
                        Ok(inverse) => inverses.push(inverse),
                        Err(err) => {
                            // Retour arrière : on défait ce qui a déjà été appliqué.
                            for inverse in inverses.into_iter().rev() {
                                inverse.apply(doc).expect(
                                    "l'inverse d'une commande appliquée s'applique toujours",
                                );
                            }
                            return Err(err);
                        }
                    }
                }
                inverses.reverse();
                Batch {
                    label,
                    commands: inverses,
                }
            }
        })
    }

    /// Supprime un personnage après l'avoir retiré de toutes les cases et bulles qui
    /// l'utilisent, en une seule étape annulable.
    pub fn remove_character(doc: &Document, id: CharacterId) -> Command {
        let mut commands = Vec::new();
        for panel in doc.pages().flat_map(|p| p.panels.iter()) {
            if panel.characters.contains(&id) {
                commands.push(Command::SetPanelCharacters {
                    id: panel.id,
                    characters: panel
                        .characters
                        .iter()
                        .copied()
                        .filter(|c| *c != id)
                        .collect(),
                });
            }
            for balloon in panel.balloons.iter().filter(|b| b.speaker == Some(id)) {
                commands.push(Command::UpdateBalloon {
                    balloon: Balloon {
                        speaker: None,
                        ..balloon.clone()
                    },
                });
            }
        }
        commands.push(Command::RemoveCharacter { id });
        Command::Batch {
            label: "supprimer un personnage".into(),
            commands,
        }
    }

    /// Redécoupe une planche selon un gabarit. Les cases existantes gardent leur contenu
    /// (dans l'ordre de lecture) ; les cases en trop sont supprimées.
    pub fn apply_layout(doc: &Document, page: PageId, layout: LayoutTemplate) -> Option<Command> {
        let current = doc.page(page)?;
        let frames = layout.frames(&doc.meta.format);
        let mut commands = Vec::new();
        for (i, frame) in frames.iter().enumerate() {
            match current.panels.get(i) {
                Some(panel) => commands.push(Command::SetPanelFrame {
                    id: panel.id,
                    frame: *frame,
                }),
                None => commands.push(Command::AddPanel {
                    page,
                    index: i,
                    panel: Panel::new(*frame),
                }),
            }
        }
        for panel in current.panels.iter().skip(frames.len()) {
            commands.push(Command::RemovePanel { id: panel.id });
        }
        Some(Command::Batch {
            label: "changer le gabarit".into(),
            commands,
        })
    }

    /// Coupe une case en deux (côte à côte si `vertical`, sinon l'une au-dessus de l'autre).
    /// La première moitié garde le contenu de la case.
    pub fn split_panel(doc: &Document, id: PanelId, vertical: bool) -> Option<Command> {
        let (page, index) = doc.locate_panel(id)?;
        let panel = doc.panel(id)?;
        let (a, b) = panel
            .frame
            .split(vertical, 0.5, doc.meta.format.gutter_mm)?;
        Some(Command::Batch {
            label: "couper la case".into(),
            commands: vec![
                Command::SetPanelFrame { id, frame: a },
                Command::AddPanel {
                    page,
                    index: index + 1,
                    panel: Panel::new(b),
                },
            ],
        })
    }
}

// ---------------------------------------------------------------------------
// Validation

fn check_title(title: &str) -> Result<String, CoreError> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err(CoreError::EmptyTitle);
    }
    if trimmed.chars().count() > MAX_TITLE_LEN {
        return Err(CoreError::TextTooLong);
    }
    Ok(trimmed.to_owned())
}

fn check_text(text: String) -> Result<String, CoreError> {
    if text.chars().count() > MAX_TEXT_LEN {
        return Err(CoreError::TextTooLong);
    }
    Ok(text)
}

fn check_frame(doc: &Document, frame: &Rect) -> Result<(), CoreError> {
    if !frame.is_valid() || !doc.meta.format.page_rect().contains_rect(frame) {
        return Err(CoreError::InvalidGeometry);
    }
    Ok(())
}

fn check_characters(doc: &Document, ids: &[CharacterId]) -> Result<(), CoreError> {
    for (i, id) in ids.iter().enumerate() {
        if doc.character(*id).is_none() {
            return Err(CoreError::NotFound("personnage"));
        }
        if ids[..i].contains(id) {
            return Err(CoreError::DuplicateId);
        }
    }
    Ok(())
}

fn check_image(image: &ImageLayer) -> Result<(), CoreError> {
    if !image.image.is_well_formed() {
        return Err(CoreError::InvalidImage);
    }
    let scale_ok = image.scale.is_finite() && image.scale > 0.0;
    if !scale_ok || !image.offset.is_finite() {
        return Err(CoreError::InvalidGeometry);
    }
    Ok(())
}

fn check_balloon_fields(doc: &Document, balloon: &Balloon) -> Result<(), CoreError> {
    check_frame(doc, &balloon.frame)?;
    if let Some(tail) = balloon.tail
        && (!tail.is_finite() || !doc.meta.format.page_rect().contains(tail))
    {
        return Err(CoreError::InvalidGeometry);
    }
    if let Some(speaker) = balloon.speaker
        && doc.character(speaker).is_none()
    {
        return Err(CoreError::NotFound("personnage"));
    }
    check_text(balloon.text.clone()).map(|_| ())
}

fn check_character_fields(character: &Character) -> Result<(), CoreError> {
    check_title(&character.name)?;
    check_text(character.description.clone())?;
    if let Some(img) = &character.reference_image
        && !img.is_well_formed()
    {
        return Err(CoreError::InvalidImage);
    }
    Ok(())
}

fn character_is_used(doc: &Document, id: CharacterId) -> bool {
    doc.pages().flat_map(|p| p.panels.iter()).any(|panel| {
        panel.characters.contains(&id) || panel.balloons.iter().any(|b| b.speaker == Some(id))
    })
}

fn validate_page(doc: &Document, page: &Page, ids: &mut IdSet) -> Result<(), CoreError> {
    ids.insert(page.id.0)?;
    check_text(page.script.clone())?;
    for panel in &page.panels {
        validate_panel(doc, panel, ids)?;
    }
    Ok(())
}

fn validate_panel(doc: &Document, panel: &Panel, ids: &mut IdSet) -> Result<(), CoreError> {
    ids.insert(panel.id.0)?;
    check_frame(doc, &panel.frame)?;
    check_text(panel.script.clone())?;
    check_characters(doc, &panel.characters)?;
    if let Some(image) = &panel.image {
        check_image(image)?;
    }
    for balloon in &panel.balloons {
        validate_balloon(doc, balloon, ids)?;
    }
    Ok(())
}

fn validate_balloon(doc: &Document, balloon: &Balloon, ids: &mut IdSet) -> Result<(), CoreError> {
    ids.insert(balloon.id.0)?;
    check_balloon_fields(doc, balloon)
}

/// Ensemble des identifiants déjà présents, pour refuser les doublons.
struct IdSet(std::collections::HashSet<Uuid>);

impl IdSet {
    fn of(doc: &Document) -> Self {
        let mut set = std::collections::HashSet::new();
        set.extend(doc.chapters.iter().map(|c| c.id.0));
        set.extend(doc.characters.iter().map(|c| c.id.0));
        for page in doc.pages() {
            set.insert(page.id.0);
            for panel in &page.panels {
                set.insert(panel.id.0);
                set.extend(panel.balloons.iter().map(|b| b.id.0));
            }
        }
        Self(set)
    }

    fn insert(&mut self, id: Uuid) -> Result<(), CoreError> {
        if self.0.insert(id) {
            Ok(())
        } else {
            Err(CoreError::DuplicateId)
        }
    }
}

/// Vérifie qu'un document chargé depuis le disque respecte tous les invariants.
///
/// # Errors
///
/// Le premier invariant violé : identifiant en double, titre vide, géométrie invalide,
/// référence vers un personnage ou une image inexistants…
pub fn validate_document(doc: &Document) -> Result<(), CoreError> {
    check_title(&doc.meta.title)?;
    if doc.chapters.is_empty() {
        return Err(CoreError::LastChapter);
    }
    let format = doc.meta.format;
    if !(format.page_rect().is_valid() && format.content_rect().is_valid()) {
        return Err(CoreError::InvalidGeometry);
    }
    let mut ids = IdSet(std::collections::HashSet::default());
    for character in &doc.characters {
        ids.insert(character.id.0)?;
        check_character_fields(character)?;
    }
    for chapter in &doc.chapters {
        ids.insert(chapter.id.0)?;
        check_title(&chapter.title)?;
        for page in &chapter.pages {
            validate_page(doc, page, &mut ids)?;
        }
    }
    Ok(())
}
