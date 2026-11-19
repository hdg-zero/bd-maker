//! État de l'application, messages et logique de mise à jour (architecture Elm d'iced).

use crate::palette;
use crate::recent::{self, RecentProjects};
use crate::theme::NoticeKind;
use bd_core::{
    Balloon, BalloonId, BalloonKind, Character, CharacterId, Command, Document, Editor,
    LayoutTemplate, PageId, PanelId, ProjectKind,
};
use bd_store::{Opened, ProjectFile, StoreError};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{operation, text_editor};
use iced::{Subscription, Task, event, window};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const PALETTE_INPUT: &str = "palette-input";
pub const NEW_TITLE_INPUT: &str = "new-title-input";

/// Les trois espaces de travail, dans l'ordre du geste de l'auteur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Space {
    Write,
    Breakdown,
    Layout,
}

impl Space {
    pub const ALL: [Space; 3] = [Space::Write, Space::Breakdown, Space::Layout];

    pub fn label(self) -> &'static str {
        match self {
            Space::Write => "Écrire",
            Space::Breakdown => "Découper",
            Space::Layout => "Mettre en planche",
        }
    }

    pub fn shortcut(self) -> &'static str {
        match self {
            Space::Write => "Ctrl+1",
            Space::Breakdown => "Ctrl+2",
            Space::Layout => "Ctrl+3",
        }
    }
}

pub fn kind_label(kind: ProjectKind) -> &'static str {
    match kind {
        ProjectKind::Album => "Album",
        ProjectKind::Strip => "Strip",
        ProjectKind::ShortStory => "Histoire courte",
    }
}

pub fn kind_description(kind: ProjectKind) -> &'static str {
    match kind {
        ProjectKind::Album => "Grand format franco-belge, planches de 9 cases",
        ProjectKind::Strip => "Une bande de 3 cases, idéale pour un gag",
        ProjectKind::ShortStory => "Quelques pages A4 de 6 cases, faciles à imprimer",
    }
}

/// Identifiant du champ de texte d'une bulle (pour lui donner le focus).
pub fn balloon_input_id(id: BalloonId) -> iced::widget::Id {
    iced::widget::Id::from(format!("bulle-{}", id.0))
}

pub fn balloon_kind_label(kind: BalloonKind) -> &'static str {
    match kind {
        BalloonKind::Speech => "Parole",
        BalloonKind::Shout => "Cri",
        BalloonKind::Thought => "Pensée",
        BalloonKind::Whisper => "Murmure",
        BalloonKind::Caption => "Récitatif",
        BalloonKind::Sfx => "Onomatopée",
        BalloonKind::Boxed => "Carrée",
        BalloonKind::Radio => "Radio, téléphone",
        BalloonKind::Shaky => "Tremblante",
        BalloonKind::Icy => "Glaciale",
        BalloonKind::Monster => "Monstre",
    }
}

/// Taille d'une bulle d'après son texte (le corps du lettrage est fixe).
fn balloon_size(
    images: &crate::images::ImageCache,
    kind: BalloonKind,
    text: &str,
    panel_w: f32,
) -> (f32, f32) {
    let lettering = images.lettering();
    if kind == BalloonKind::Sfx {
        let em = bd_render::default_size_mm(kind);
        let w = lettering.line_width(kind, &bd_render::prepare(text), em);
        return (w + 2.0, em + 2.0);
    }
    let max_text = (panel_w * 0.58).clamp(22.0, 52.0);
    bd_render::fit_balloon(lettering, kind, text, max_text)
}

/// Redimensionne la bulle pour son nouveau texte en gardant son centre (le haut et le
/// bord gauche pour un récitatif, calé dans son coin).
fn resize_keep_center(
    b: &mut Balloon,
    images: &crate::images::ImageCache,
    text: &str,
    panel_w: f32,
) {
    let (w, h) = balloon_size(images, b.kind, text, panel_w);
    if b.kind == BalloonKind::Caption {
        b.frame = bd_core::Rect::new(b.frame.x, b.frame.y, w, h);
    } else {
        let c = b.frame.center();
        b.frame = bd_core::Rect::new(c.x - w / 2.0, c.y - h / 2.0, w, h);
    }
}

pub fn layout_label(layout: LayoutTemplate) -> &'static str {
    match layout {
        LayoutTemplate::Splash => "Pleine page",
        LayoutTemplate::Grid4 => "4 cases",
        LayoutTemplate::Grid6 => "6 cases",
        LayoutTemplate::Grid9 => "9 cases",
        LayoutTemplate::Waffle12 => "Gaufrier 12 cases",
        LayoutTemplate::Bands3 => "3 bandes",
        LayoutTemplate::Strip3 => "Strip 3 cases",
        LayoutTemplate::Strip4 => "Strip 4 cases",
        LayoutTemplate::Opening => "Ouverture",
        LayoutTemplate::Zigzag => "Zigzag",
        LayoutTemplate::TallLeft => "Colonne",
        LayoutTemplate::Finale => "Final",
        LayoutTemplate::Rhythm => "Rythme",
        LayoutTemplate::Spotlight => "Gros plan",
    }
}

#[derive(Debug, Clone)]
pub struct Notice {
    pub kind: NoticeKind,
    pub text: String,
    pub until: Instant,
}

/// Écran d'accueil.
#[derive(Debug)]
pub struct Welcome {
    pub new_title: String,
    pub new_kind: ProjectKind,
    pub recent: RecentProjects,
}

/// Projet ouvert.
pub struct Project {
    pub editor: Editor,
    pub file: ProjectFile,
    pub space: Space,
    pub page: PageId,
    pub panel: Option<PanelId>,
    /// Bulle sélectionnée (dans la case sélectionnée).
    pub balloon: Option<BalloonId>,
    /// Clé OpenRouter (dessin des cases), et la saisie en cours.
    pub ai_key: Option<String>,
    pub key_draft: String,
    /// Cases en cours de dessin.
    pub drawing: std::collections::HashSet<PanelId>,
    pub synopsis: text_editor::Content,
    pub page_script: text_editor::Content,
    pub last_edit: Option<Instant>,
    /// Illustrations des cases, décodées depuis le fichier projet.
    pub images: crate::images::ImageCache,
}

impl Project {
    pub fn doc(&self) -> &Document {
        self.editor.document()
    }

    /// Recale la sélection et les éditeurs de texte sur le document (après annuler, etc.).
    fn sync(&mut self) {
        let doc = self.editor.document();
        if doc.page(self.page).is_none() {
            self.page = doc.pages().next().map(|p| p.id).unwrap_or(self.page);
        }
        if let Some(panel) = self.panel
            && doc.locate_panel(panel).map(|(p, _)| p) != Some(self.page)
        {
            self.panel = None;
        }
        self.synopsis = text_editor::Content::with_text(&doc.meta.synopsis);
        self.page_script = text_editor::Content::with_text(
            doc.page(self.page)
                .map(|p| p.script.as_str())
                .unwrap_or_default(),
        );
    }

    fn select_page(&mut self, page: PageId) {
        if self.doc().page(page).is_some() && page != self.page {
            self.editor.seal();
            self.page = page;
            self.panel = None;
            self.sync();
        }
    }

    fn page_offset(&self, delta: isize) -> Option<PageId> {
        let ids: Vec<PageId> = self.doc().pages().map(|p| p.id).collect();
        let i = ids.iter().position(|p| *p == self.page)? as isize + delta;
        ids.get(usize::try_from(i).ok()?).copied()
    }
}

pub enum Screen {
    Welcome(Welcome),
    Project(Box<Project>),
}

/// Une entrée de la palette de commandes.
#[derive(Debug, Clone)]
pub struct PaletteEntry {
    pub label: String,
    pub hint: &'static str,
    pub message: Message,
}

#[derive(Debug, Default)]
pub struct PaletteState {
    pub open: bool,
    pub query: String,
    pub selected: usize,
}

pub struct App {
    pub screen: Screen,
    pub palette: PaletteState,
    pub notice: Option<Notice>,
}

#[derive(Debug, Clone)]
pub enum Message {
    // Accueil
    NewTitleChanged(String),
    NewKindSelected(ProjectKind),
    CreateProject,
    OpenRecent(PathBuf),
    ForgetRecent(PathBuf),
    OpenDialog,
    OpenPicked(Option<PathBuf>),

    // Navigation
    SwitchSpace(Space),
    SelectPage(PageId),
    SelectPanel(Option<PanelId>),
    PreviousPage,
    NextPage,

    // Édition
    SetTitle(String),
    SynopsisEdited(text_editor::Action),
    PageScriptEdited(text_editor::Action),
    PanelScriptChanged(PanelId, String),
    AddPage,
    DeletePage,
    MovePage(isize),
    ApplyLayout(LayoutTemplate),
    SplitPanel { vertical: bool },
    DeletePanel,
    AddCharacter,
    CharacterNameChanged(CharacterId, String),
    CharacterDescriptionChanged(CharacterId, String),
    RemoveCharacter(CharacterId),
    TogglePanelCharacter(PanelId, CharacterId),
    AddBalloon(BalloonKind),
    SelectBalloon(Option<BalloonId>),
    BalloonTextChanged(BalloonId, String),
    BalloonKindChanged(BalloonId, BalloonKind),
    MoveBalloon(BalloonId, bd_core::Rect),
    AimBalloonTail(BalloonId, bd_core::Point),
    DeleteBalloon(BalloonId),
    BalloonColorChanged(BalloonId, Option<[u8; 3]>),
    KeyDraftChanged(String),
    SaveKey,
    DrawPanel(PanelId),
    DrawEmptyPanels,
    PanelDrawn(PanelId, Result<Vec<u8>, String>),
    Undo,
    Redo,

    // Fichier
    SaveNow,
    SaveVersion,
    ExportFolder,
    ExportFolderPicked(Option<PathBuf>),
    ExportPdf,
    ExportPdfPicked(Option<PathBuf>),
    CloseProject,

    // Palette
    TogglePalette,
    ClosePalette,
    PaletteQuery(String),
    PaletteMove(isize),
    PaletteRun(usize),
    PaletteRunSelected,

    // Système
    Shortcut(Shortcut),
    Tick,
    CloseRequested(window::Id),
    DismissNotice,
}

/// Raccourcis clavier globaux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Palette,
    Undo,
    Redo,
    Save,
    Space(usize),
    Escape,
    Up,
    Down,
    Enter,
    PageUp,
    PageDown,
}

fn shortcut_from_event(
    event: iced::Event,
    status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return None;
    };
    let ctrl = modifiers.command();
    let shortcut = match key.as_ref() {
        Key::Character("k") if ctrl => Shortcut::Palette,
        Key::Character("z") if ctrl && modifiers.shift() => Shortcut::Redo,
        Key::Character("z") if ctrl => Shortcut::Undo,
        Key::Character("y") if ctrl => Shortcut::Redo,
        Key::Character("s") if ctrl => Shortcut::Save,
        Key::Character("1") if ctrl => Shortcut::Space(0),
        Key::Character("2") if ctrl => Shortcut::Space(1),
        Key::Character("3") if ctrl => Shortcut::Space(2),
        Key::Named(Named::Escape) => Shortcut::Escape,
        Key::Named(Named::ArrowUp) => Shortcut::Up,
        Key::Named(Named::ArrowDown) => Shortcut::Down,
        Key::Named(Named::Enter) if status == event::Status::Ignored => Shortcut::Enter,
        // Ces touches servent aussi dans les champs de texte : seulement si personne ne les a prises.
        Key::Named(Named::PageUp) if status == event::Status::Ignored => Shortcut::PageUp,
        Key::Named(Named::PageDown) if status == event::Status::Ignored => Shortcut::PageDown,
        _ => return None,
    };
    Some(Message::Shortcut(shortcut))
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let app = Self {
            screen: Screen::Welcome(Welcome {
                new_title: String::new(),
                new_kind: ProjectKind::Album,
                recent: RecentProjects::load(),
            }),
            palette: PaletteState::default(),
            notice: None,
        };
        // Ouverture directe d'un projet passé en argument (`bd-maker album.bdm`).
        let task = match std::env::args_os().nth(1).map(PathBuf::from) {
            Some(path) if path.is_file() => Task::done(Message::OpenRecent(path)),
            _ => operation::focus(NEW_TITLE_INPUT),
        };
        (app, task)
    }

    pub fn title(&self) -> String {
        match &self.screen {
            Screen::Welcome(_) => "BD Maker".into(),
            Screen::Project(p) => format!("{} — BD Maker", p.doc().meta.title),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            event::listen_with(shortcut_from_event),
            iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick),
            window::close_requests().map(Message::CloseRequested),
        ])
    }

    fn info(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice {
            kind: NoticeKind::Info,
            text: text.into(),
            until: Instant::now() + Duration::from_secs(4),
        });
    }

    fn error(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice {
            kind: NoticeKind::Error,
            text: text.into(),
            until: Instant::now() + Duration::from_secs(8),
        });
    }

    fn project_mut(&mut self) -> Option<&mut Project> {
        match &mut self.screen {
            Screen::Project(p) => Some(p),
            Screen::Welcome(_) => None,
        }
    }

    /// Applique une commande au document, la journalise sur le disque et signale les erreurs.
    fn execute(&mut self, command: Command) {
        let Some(project) = self.project_mut() else {
            return;
        };
        let result = project
            .editor
            .execute(command)
            .map_err(|e| e.to_string())
            .and_then(|applied| {
                project.last_edit = Some(Instant::now());
                project
                    .file
                    .record(&applied)
                    .map_err(|e| format!("Enregistrement impossible : {e}"))
            });
        if let Err(err) = result {
            self.error(err);
        }
    }

    fn open_project(&mut self, path: PathBuf) -> Task<Message> {
        match ProjectFile::open(&path) {
            Ok((file, opened)) => {
                let Opened {
                    document,
                    recovered,
                    replayed,
                    skipped,
                } = opened;
                if recovered {
                    self.info(format!(
                        "Le projet n'avait pas été fermé correctement : votre travail a été récupéré ({replayed} modification{}).",
                        if replayed > 1 { "s" } else { "" }
                    ));
                }
                if skipped > 0 {
                    self.error(format!(
                        "{skipped} modification(s) illisible(s) ont été ignorées à l'ouverture."
                    ));
                }
                self.enter_project(file, document);
                Task::none()
            }
            Err(err) => {
                if let Screen::Welcome(w) = &mut self.screen
                    && matches!(err, StoreError::Io(_))
                {
                    w.recent.forget(&path);
                    w.recent.save();
                }
                self.error(format!(
                    "Impossible d'ouvrir « {} » : {err}",
                    path.display()
                ));
                Task::none()
            }
        }
    }

    fn enter_project(&mut self, file: ProjectFile, document: Document) {
        let mut recent = RecentProjects::load();
        recent.touch(file.path(), &document.meta.title);
        recent.save();
        let page = document
            .pages()
            .next()
            .map(|p| p.id)
            .expect("un projet a au moins une planche");
        let mut project = Project {
            editor: Editor::new(document),
            file,
            space: Space::Write,
            page,
            panel: None,
            balloon: None,
            ai_key: bd_ai::ApiKey::load(),
            key_draft: String::new(),
            drawing: Default::default(),
            synopsis: text_editor::Content::new(),
            page_script: text_editor::Content::new(),
            last_edit: None,
            images: crate::images::ImageCache::default(),
        };
        project.images.load(&project.file);
        project.sync();
        self.screen = Screen::Project(Box::new(project));
    }

    /// Ferme proprement le projet courant (instantané final, fichier compacté).
    fn close_project(&mut self) -> Result<(), String> {
        let screen = std::mem::replace(
            &mut self.screen,
            Screen::Welcome(Welcome {
                new_title: String::new(),
                new_kind: ProjectKind::Album,
                recent: RecentProjects::default(),
            }),
        );
        let result = if let Screen::Project(project) = screen {
            let Project { editor, file, .. } = *project;
            let mut recent = RecentProjects::load();
            recent.touch(file.path(), &editor.document().meta.title);
            recent.save();
            file.close(editor.document()).map_err(|e| e.to_string())
        } else {
            Ok(())
        };
        if let Screen::Welcome(w) = &mut self.screen {
            w.recent = RecentProjects::load();
        }
        self.palette = PaletteState::default();
        result
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            // --- Accueil -------------------------------------------------------
            Message::NewTitleChanged(t) => {
                if let Screen::Welcome(w) = &mut self.screen {
                    w.new_title = t;
                }
            }
            Message::NewKindSelected(k) => {
                if let Screen::Welcome(w) = &mut self.screen {
                    w.new_kind = k;
                }
            }
            Message::CreateProject => {
                let Screen::Welcome(w) = &self.screen else {
                    return Task::none();
                };
                let title = if w.new_title.trim().is_empty() {
                    "Ma première BD".to_owned()
                } else {
                    w.new_title.trim().to_owned()
                };
                let doc = Document::new(&title, w.new_kind);
                let path = recent::new_project_path(&recent::projects_dir(), &title);
                match ProjectFile::create(&path, &doc) {
                    Ok(file) => {
                        self.enter_project(file, doc);
                        self.info(format!("Projet créé dans {}", path.display()));
                    }
                    Err(err) => self.error(format!("Création impossible : {err}")),
                }
            }
            Message::OpenRecent(path) => return self.open_project(path),
            Message::ForgetRecent(path) => {
                if let Screen::Welcome(w) = &mut self.screen {
                    w.recent.forget(&path);
                    w.recent.save();
                }
            }
            Message::OpenDialog => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Ouvrir un projet BD Maker")
                            .add_filter("Projet BD Maker", &[bd_store::FILE_EXTENSION])
                            .set_directory(recent::projects_dir())
                            .pick_file()
                            .await
                            .map(|f| f.path().to_path_buf())
                    },
                    Message::OpenPicked,
                );
            }
            Message::OpenPicked(Some(path)) => return self.open_project(path),
            Message::OpenPicked(None) => {}

            // --- Navigation ----------------------------------------------------
            Message::SwitchSpace(space) => {
                if let Some(p) = self.project_mut() {
                    p.editor.seal();
                    p.space = space;
                }
            }
            Message::SelectPage(page) => {
                if let Some(p) = self.project_mut() {
                    p.select_page(page);
                }
            }
            Message::SelectPanel(panel) => {
                if let Some(p) = self.project_mut() {
                    p.editor.seal();
                    p.panel = panel;
                    p.balloon = None;
                }
            }
            Message::SelectBalloon(balloon) => {
                if let Some(p) = self.project_mut() {
                    p.editor.seal();
                    if let Some((panel, _)) = balloon.and_then(|b| p.doc().locate_balloon(b)) {
                        p.panel = Some(panel);
                    }
                    p.balloon = balloon;
                }
            }
            Message::AddBalloon(kind) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let Some(panel) = p.panel.and_then(|id| p.doc().panel(id)).cloned() else {
                    return Task::none();
                };
                let text = match kind {
                    BalloonKind::Caption => "Pendant ce temps…",
                    BalloonKind::Sfx => "Boum !",
                    BalloonKind::Shout => "Attention !",
                    BalloonKind::Thought => "Hmm…",
                    BalloonKind::Radio => "Allô ? Vous m'entendez ?",
                    BalloonKind::Shaky => "J'ai… j'ai froid…",
                    BalloonKind::Icy => "Sortez d'ici.",
                    BalloonKind::Monster => "Grrraaah !",
                    _ => "Bonjour !",
                };
                let (w, h) = balloon_size(&p.images, kind, text, panel.frame.width);
                let f = panel.frame;
                // Première place libre en partant du haut de la case.
                let x = f.x + (f.width - w) / 2.0;
                let free = |y: f32| {
                    panel.balloons.iter().all(|b| {
                        let o = b.frame;
                        x + w <= o.x || o.right() <= x || y + h <= o.y || o.bottom() <= y
                    })
                };
                let mut top = f.y + 2.0;
                while !free(top) && top + h < f.bottom() - 2.0 {
                    top += 1.0;
                }
                if !free(top) {
                    top = f.y + 2.0;
                }
                let frame = if kind == BalloonKind::Caption {
                    bd_core::Rect::new(f.x, f.y, w, h)
                } else {
                    bd_core::Rect::new(x, top, w, h)
                };
                let tail = kind.has_tail().then(|| {
                    bd_core::Point::new(
                        f.x + f.width * 0.5,
                        (frame.bottom() + 12.0).min(f.bottom() - 2.0),
                    )
                });
                let balloon = Balloon {
                    id: BalloonId::new(),
                    kind,
                    frame,
                    tail,
                    text: text.to_owned(),
                    speaker: panel.characters.first().copied(),
                    angle: if kind == BalloonKind::Sfx { -8.0 } else { 0.0 },
                    color: None,
                };
                let id = balloon.id;
                p.editor.seal();
                p.balloon = Some(id);
                self.execute(Command::AddBalloon {
                    panel: panel.id,
                    index: panel.balloons.len(),
                    balloon,
                });
                return operation::focus(balloon_input_id(id));
            }
            Message::BalloonTextChanged(id, text) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let Some(mut b) = p.doc().balloon(id).cloned() else {
                    return Task::none();
                };
                let panel_w = p
                    .doc()
                    .locate_balloon(id)
                    .and_then(|(panel, _)| p.doc().panel(panel))
                    .map(|c| c.frame.width)
                    .unwrap_or(80.0);
                resize_keep_center(&mut b, &p.images, &text, panel_w);
                b.text = text;
                self.execute(Command::UpdateBalloon { balloon: b });
            }
            Message::BalloonKindChanged(id, kind) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let Some(mut b) = p.doc().balloon(id).cloned() else {
                    return Task::none();
                };
                let panel = p
                    .doc()
                    .locate_balloon(id)
                    .and_then(|(c, _)| p.doc().panel(c))
                    .cloned();
                let panel_w = panel.as_ref().map(|c| c.frame.width).unwrap_or(80.0);
                let old_kind = b.kind;
                b.kind = kind;
                let text = b.text.clone();
                resize_keep_center(&mut b, &p.images, &text, panel_w);
                if !kind.has_tail() {
                    b.tail = None;
                } else if b.tail.is_none() {
                    b.tail = Some(bd_core::Point::new(
                        b.frame.center().x,
                        b.frame.bottom() + 10.0,
                    ));
                }
                b.angle = if kind == BalloonKind::Sfx { -8.0 } else { 0.0 };
                // Couleur des lettres (onomatopée) et couleur du fond (bulle) ne se
                // transposent pas l'une dans l'autre ; glaciale et monstre ont la leur.
                if (kind == BalloonKind::Sfx) != (old_kind == BalloonKind::Sfx)
                    || matches!(kind, BalloonKind::Icy | BalloonKind::Monster)
                {
                    b.color = None;
                }
                p.editor.seal();
                self.execute(Command::UpdateBalloon { balloon: b });
            }
            Message::MoveBalloon(id, frame) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                if let Some(mut b) = p.doc().balloon(id).cloned() {
                    b.frame = frame;
                    p.editor.seal();
                    self.execute(Command::UpdateBalloon { balloon: b });
                }
            }
            Message::AimBalloonTail(id, tail) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                if let Some(mut b) = p.doc().balloon(id).cloned() {
                    b.tail = Some(tail);
                    p.editor.seal();
                    self.execute(Command::UpdateBalloon { balloon: b });
                }
            }
            Message::BalloonColorChanged(id, color) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                if let Some(mut b) = p.doc().balloon(id).cloned() {
                    b.color = color;
                    p.editor.seal();
                    self.execute(Command::UpdateBalloon { balloon: b });
                }
            }
            Message::KeyDraftChanged(s) => {
                if let Some(p) = self.project_mut() {
                    p.key_draft = s;
                }
            }
            Message::SaveKey => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let key = p.key_draft.trim().to_owned();
                if key.is_empty() {
                    return Task::none();
                }
                let saved = bd_ai::ApiKey::save(&key);
                p.ai_key = Some(key);
                p.key_draft.clear();
                match saved {
                    Ok(()) => self.info("Clé OpenRouter enregistrée sur cet ordinateur."),
                    Err(err) => self.error(format!(
                        "Clé utilisée pour cette session, mais non enregistrée : {err}"
                    )),
                }
            }
            Message::DrawEmptyPanels => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let empty: Vec<PanelId> = p
                    .doc()
                    .page(p.page)
                    .map(|page| {
                        page.panels
                            .iter()
                            .filter(|c| c.image.is_none())
                            .map(|c| c.id)
                            .collect()
                    })
                    .unwrap_or_default();
                return Task::batch(
                    empty
                        .into_iter()
                        .map(|id| Task::done(Message::DrawPanel(id))),
                );
            }
            Message::DrawPanel(id) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let Some(key) = p.ai_key.clone() else {
                    self.error(
                        "Saisissez d'abord votre clé OpenRouter dans l'inspecteur de la case.",
                    );
                    return Task::none();
                };
                let Some(panel) = p.doc().panel(id) else {
                    return Task::none();
                };
                if panel.script.trim().is_empty() {
                    self.error("Décrivez d'abord ce qu'on voit dans la case.");
                    return Task::none();
                }
                let prompt = bd_ai::panel_prompt(p.doc(), panel);
                let aspect = bd_ai::nearest_aspect(panel.frame.width, panel.frame.height);
                if !p.drawing.insert(id) {
                    return Task::none();
                }
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            bd_ai::generate_image(&key, bd_ai::DEFAULT_MODEL, &prompt, aspect)
                                .map_err(|e| e.to_string())
                        })
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    move |result| Message::PanelDrawn(id, result),
                );
            }
            Message::PanelDrawn(id, result) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                p.drawing.remove(&id);
                let bytes = match result {
                    Ok(bytes) => bytes,
                    Err(err) => {
                        self.error(format!("Dessin impossible : {err}"));
                        return Task::none();
                    }
                };
                let stored = p.file.put_image(&bytes);
                match stored {
                    Ok(hash) => {
                        p.images.load(&p.file);
                        p.editor.seal();
                        self.execute(Command::SetPanelImage {
                            id,
                            image: Some(bd_core::ImageLayer {
                                image: hash,
                                offset: bd_core::Point::default(),
                                scale: 1.0,
                            }),
                        });
                        self.info("Case dessinée. Ctrl+Z pour revenir à l'image précédente.");
                    }
                    Err(err) => self.error(format!("Image non enregistrée : {err}")),
                }
            }
            Message::DeleteBalloon(id) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                p.editor.seal();
                if p.balloon == Some(id) {
                    p.balloon = None;
                }
                self.execute(Command::RemoveBalloon { id });
                self.info("Bulle supprimée. Ctrl+Z pour annuler.");
            }
            Message::PreviousPage | Message::NextPage => {
                if let Some(p) = self.project_mut() {
                    let delta = if matches!(message, Message::NextPage) {
                        1
                    } else {
                        -1
                    };
                    if let Some(page) = p.page_offset(delta) {
                        p.select_page(page);
                    }
                }
            }

            // --- Édition -------------------------------------------------------
            Message::SetTitle(title) => {
                if title.trim().is_empty() {
                    // Le cœur refuse un titre vide : on laisse l'utilisateur finir de taper.
                    return Task::none();
                }
                self.execute(Command::SetTitle { title });
            }
            Message::SynopsisEdited(action) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let is_edit = action.is_edit();
                p.synopsis.perform(action);
                if is_edit {
                    let synopsis = p.synopsis.text();
                    self.execute(Command::SetSynopsis { synopsis });
                }
            }
            Message::PageScriptEdited(action) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let is_edit = action.is_edit();
                p.page_script.perform(action);
                if is_edit {
                    let command = Command::SetPageScript {
                        id: p.page,
                        script: p.page_script.text(),
                    };
                    self.execute(command);
                }
            }
            Message::PanelScriptChanged(id, script) => {
                self.execute(Command::SetPanelScript { id, script });
            }
            Message::AddPage => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let doc = p.doc();
                let loc = doc.locate_page(p.page).expect("planche courante");
                let chapter = doc.chapters[loc.chapter].id;
                let layout = doc.meta.kind.default_layout();
                let page = bd_core::Page::with_layout(&doc.meta.format, layout);
                let id = page.id;
                p.editor.seal();
                self.execute(Command::AddPage {
                    chapter,
                    index: loc.page + 1,
                    page,
                });
                if let Some(p) = self.project_mut() {
                    p.select_page(id);
                }
            }
            Message::DeletePage => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                if p.doc().page_count() <= 1 {
                    self.error("Un album garde au moins une planche.");
                    return Task::none();
                }
                let id = p.page;
                let next = p.page_offset(1).or_else(|| p.page_offset(-1));
                self.execute(Command::RemovePage { id });
                if let Some(p) = self.project_mut() {
                    if let Some(next) = next {
                        p.select_page(next);
                    }
                    p.sync();
                }
                self.info("Planche supprimée. Ctrl+Z pour annuler.");
            }
            Message::MovePage(delta) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let doc = p.doc();
                let loc = doc.locate_page(p.page).expect("planche courante");
                let len = doc.chapters[loc.chapter].pages.len() as isize;
                let to = loc.page as isize + delta;
                if (0..len).contains(&to) {
                    let command = Command::MovePage {
                        id: p.page,
                        chapter: doc.chapters[loc.chapter].id,
                        index: to as usize,
                    };
                    self.execute(command);
                }
            }
            Message::ApplyLayout(layout) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                if let Some(command) = Command::apply_layout(p.doc(), p.page, layout) {
                    p.panel = None;
                    self.execute(command);
                }
            }
            Message::SplitPanel { vertical } => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let Some(panel) = p.panel else {
                    return Task::none();
                };
                match Command::split_panel(p.doc(), panel, vertical) {
                    Some(command) => self.execute(command),
                    None => self.error("Cette case est trop petite pour être coupée."),
                }
            }
            Message::DeletePanel => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                if let Some(id) = p.panel.take() {
                    self.execute(Command::RemovePanel { id });
                }
            }
            Message::AddCharacter => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let n = p.doc().characters.len() + 1;
                let index = p.doc().characters.len();
                p.editor.seal();
                self.execute(Command::AddCharacter {
                    index,
                    character: Character::new(format!("Personnage {n}")),
                });
            }
            Message::CharacterNameChanged(id, name) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                if name.trim().is_empty() {
                    return Task::none();
                }
                if let Some(c) = p.doc().character(id) {
                    let character = Character { name, ..c.clone() };
                    self.execute(Command::UpdateCharacter { character });
                }
            }
            Message::CharacterDescriptionChanged(id, description) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                if let Some(c) = p.doc().character(id) {
                    let character = Character {
                        description,
                        ..c.clone()
                    };
                    self.execute(Command::UpdateCharacter { character });
                }
            }
            Message::RemoveCharacter(id) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let command = Command::remove_character(p.doc(), id);
                p.editor.seal();
                self.execute(command);
                self.info("Personnage supprimé. Ctrl+Z pour annuler.");
            }
            Message::TogglePanelCharacter(panel, character) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                if let Some(current) = p.doc().panel(panel) {
                    let mut characters = current.characters.clone();
                    if let Some(i) = characters.iter().position(|c| *c == character) {
                        characters.remove(i);
                    } else {
                        characters.push(character);
                    }
                    self.execute(Command::SetPanelCharacters {
                        id: panel,
                        characters,
                    });
                }
            }
            Message::Undo | Message::Redo => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let applied = if matches!(message, Message::Undo) {
                    p.editor.undo()
                } else {
                    p.editor.redo()
                };
                if let Some(applied) = applied {
                    p.sync();
                    if let Err(err) = p.file.record(&applied) {
                        self.error(format!("Enregistrement impossible : {err}"));
                    }
                }
            }

            // --- Fichier -------------------------------------------------------
            Message::SaveNow => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                p.editor.seal();
                match p.file.checkpoint(p.editor.document()) {
                    Ok(()) => self.info("Tout est enregistré. (L'enregistrement est automatique.)"),
                    Err(err) => self.error(format!("Enregistrement impossible : {err}")),
                }
            }
            Message::SaveVersion => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let n = p
                    .file
                    .versions()
                    .map(|v| {
                        v.iter()
                            .filter(|v| v.kind == bd_store::VersionKind::Named)
                            .count()
                    })
                    .unwrap_or(0);
                let label = format!("Version {}", n + 1);
                match p.file.save_version(p.editor.document(), &label) {
                    Ok(_) => self.info(format!("« {label} » ajoutée à l'historique des versions.")),
                    Err(err) => self.error(format!("Version non enregistrée : {err}")),
                }
            }
            Message::ExportFolder => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Exporter le projet dans un dossier")
                            .pick_folder()
                            .await
                            .map(|f| f.path().to_path_buf())
                    },
                    Message::ExportFolderPicked,
                );
            }
            Message::ExportFolderPicked(Some(dir)) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let target = dir.join(format!("{} (dossier)", p.doc().meta.title));
                match bd_store::export_folder(&p.file, p.editor.document(), &target) {
                    Ok(()) => self.info(format!("Projet exporté dans {}", target.display())),
                    Err(err) => self.error(format!("Export impossible : {err}")),
                }
            }
            Message::ExportFolderPicked(None) => {}
            Message::ExportPdf => {
                let name = self
                    .project_mut()
                    .map(|p| format!("{}.pdf", p.doc().meta.title))
                    .unwrap_or_else(|| "album.pdf".into());
                return Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .set_title("Exporter l'album en PDF")
                            .set_file_name(name)
                            .add_filter("PDF", &["pdf"])
                            .save_file()
                            .await
                            .map(|f| f.path().to_path_buf())
                    },
                    Message::ExportPdfPicked,
                );
            }
            Message::ExportPdfPicked(Some(path)) => {
                let Some(p) = self.project_mut() else {
                    return Task::none();
                };
                let pdf = bd_render::export_pdf(p.editor.document(), &p.images.source(), true);
                match std::fs::write(&path, pdf) {
                    Ok(()) => self.info(format!("Album exporté : {}", path.display())),
                    Err(err) => self.error(format!("Export PDF impossible : {err}")),
                }
            }
            Message::ExportPdfPicked(None) => {}
            Message::CloseProject => {
                if let Err(err) = self.close_project() {
                    self.error(format!("Fermeture incomplète : {err}"));
                }
                return operation::focus(NEW_TITLE_INPUT);
            }

            // --- Palette -------------------------------------------------------
            Message::TogglePalette => {
                self.palette.open = !self.palette.open;
                self.palette.query.clear();
                self.palette.selected = 0;
                if self.palette.open {
                    return operation::focus(PALETTE_INPUT);
                }
            }
            Message::ClosePalette => self.palette = PaletteState::default(),
            Message::PaletteQuery(q) => {
                self.palette.query = q;
                self.palette.selected = 0;
            }
            Message::PaletteMove(delta) => {
                let n = self.palette_matches().len();
                if n > 0 {
                    let i = self.palette.selected as isize + delta;
                    self.palette.selected = i.rem_euclid(n as isize) as usize;
                }
            }
            Message::PaletteRun(i) => {
                let entries = self.palette_entries();
                self.palette = PaletteState::default();
                if let Some(entry) = entries.into_iter().nth(i) {
                    return self.update(entry.message);
                }
            }
            Message::PaletteRunSelected => {
                if let Some(&i) = self.palette_matches().get(self.palette.selected) {
                    return self.update(Message::PaletteRun(i));
                }
            }

            // --- Système -------------------------------------------------------
            Message::Shortcut(s) => return self.on_shortcut(s),
            Message::Tick => {
                if self
                    .notice
                    .as_ref()
                    .is_some_and(|n| Instant::now() >= n.until)
                {
                    self.notice = None;
                }
                let mut failure = None;
                if let Some(p) = self.project_mut() {
                    // Une pause d'une seconde dans la frappe clôt l'étape d'annulation.
                    if p.last_edit
                        .is_some_and(|t| t.elapsed() > Duration::from_millis(1200))
                    {
                        p.editor.seal();
                        p.last_edit = None;
                    }
                    if let Err(err) = p.file.autosave(p.editor.document()) {
                        failure = Some(format!("Sauvegarde automatique impossible : {err}"));
                    }
                }
                if let Some(err) = failure {
                    self.error(err);
                }
            }
            Message::CloseRequested(id) => {
                if let Err(err) = self.close_project() {
                    tracing::error!("fermeture incomplète : {err}");
                }
                return window::close(id).chain(iced::exit());
            }
            Message::DismissNotice => self.notice = None,
        }
        Task::none()
    }

    fn on_shortcut(&mut self, s: Shortcut) -> Task<Message> {
        if self.palette.open {
            return match s {
                Shortcut::Escape | Shortcut::Palette => self.update(Message::ClosePalette),
                Shortcut::Up => self.update(Message::PaletteMove(-1)),
                Shortcut::Down => self.update(Message::PaletteMove(1)),
                Shortcut::Enter => self.update(Message::PaletteRunSelected),
                _ => Task::none(),
            };
        }
        match (&self.screen, s) {
            (_, Shortcut::Palette) => self.update(Message::TogglePalette),
            (Screen::Welcome(_), Shortcut::Enter) => self.update(Message::CreateProject),
            (Screen::Project(_), Shortcut::Undo) => self.update(Message::Undo),
            (Screen::Project(_), Shortcut::Redo) => self.update(Message::Redo),
            (Screen::Project(_), Shortcut::Save) => self.update(Message::SaveNow),
            (Screen::Project(_), Shortcut::Space(i)) => {
                self.update(Message::SwitchSpace(Space::ALL[i]))
            }
            (Screen::Project(_), Shortcut::PageUp) => self.update(Message::PreviousPage),
            (Screen::Project(_), Shortcut::PageDown) => self.update(Message::NextPage),
            (Screen::Project(p), Shortcut::Escape) if p.panel.is_some() => {
                self.update(Message::SelectPanel(None))
            }
            _ => Task::none(),
        }
    }

    /// Toutes les actions proposées par la palette dans le contexte courant.
    pub fn palette_entries(&self) -> Vec<PaletteEntry> {
        let mut out = Vec::new();
        let mut push = |label: String, hint: &'static str, message: Message| {
            out.push(PaletteEntry {
                label,
                hint,
                message,
            });
        };
        match &self.screen {
            Screen::Welcome(w) => {
                push("Créer le projet".into(), "", Message::CreateProject);
                push("Ouvrir un projet…".into(), "", Message::OpenDialog);
                for kind in ProjectKind::ALL {
                    push(
                        format!("Genre : {}", kind_label(kind)),
                        "",
                        Message::NewKindSelected(kind),
                    );
                }
                for r in &w.recent.items {
                    push(
                        format!("Ouvrir « {} »", r.title),
                        "récent",
                        Message::OpenRecent(r.path.clone()),
                    );
                }
            }
            Screen::Project(p) => {
                let doc = p.doc();
                for space in Space::ALL {
                    push(
                        format!("Aller à l'espace {}", space.label()),
                        space.shortcut(),
                        Message::SwitchSpace(space),
                    );
                }
                push("Nouvelle planche".into(), "", Message::AddPage);
                push("Planche suivante".into(), "Page↓", Message::NextPage);
                push("Planche précédente".into(), "Page↑", Message::PreviousPage);
                push("Supprimer la planche".into(), "", Message::DeletePage);
                for layout in LayoutTemplate::ALL {
                    push(
                        format!("Gabarit : {}", layout_label(layout)),
                        "",
                        Message::ApplyLayout(layout),
                    );
                }
                if p.panel.is_some() {
                    push(
                        "Couper la case (côte à côte)".into(),
                        "",
                        Message::SplitPanel { vertical: true },
                    );
                    push(
                        "Couper la case (l'une sous l'autre)".into(),
                        "",
                        Message::SplitPanel { vertical: false },
                    );
                    push("Supprimer la case".into(), "", Message::DeletePanel);
                }
                if let Some(panel) = p.panel {
                    push(
                        "Dessiner cette case (IA)".into(),
                        "",
                        Message::DrawPanel(panel),
                    );
                }
                push(
                    "Dessiner les cases vides de la planche (IA)".into(),
                    "",
                    Message::DrawEmptyPanels,
                );
                push("Ajouter un personnage".into(), "", Message::AddCharacter);
                if let Some(label) = p.editor.undo_label() {
                    push(format!("Annuler : {label}"), "Ctrl+Z", Message::Undo);
                }
                if let Some(label) = p.editor.redo_label() {
                    push(format!("Rétablir : {label}"), "Ctrl+Maj+Z", Message::Redo);
                }
                push("Enregistrer maintenant".into(), "Ctrl+S", Message::SaveNow);
                push(
                    "Créer une version dans l'historique".into(),
                    "",
                    Message::SaveVersion,
                );
                push("Exporter l'album en PDF…".into(), "", Message::ExportPdf);
                push(
                    "Exporter en dossier (JSON + images)…".into(),
                    "",
                    Message::ExportFolder,
                );
                push("Fermer le projet".into(), "", Message::CloseProject);
                for (i, page) in doc.pages().enumerate() {
                    push(
                        format!("Aller à la planche {}", i + 1),
                        "planche",
                        Message::SelectPage(page.id),
                    );
                }
                for c in &doc.characters {
                    push(
                        format!("Personnage : {}", c.name),
                        "casting",
                        Message::SwitchSpace(Space::Write),
                    );
                }
            }
        }
        out
    }

    /// Index (dans `palette_entries`) des entrées qui correspondent à la requête.
    pub fn palette_matches(&self) -> Vec<usize> {
        let entries = self.palette_entries();
        palette::filter(
            &self.palette.query,
            entries.iter().map(|e| e.label.as_str()),
        )
    }
}
