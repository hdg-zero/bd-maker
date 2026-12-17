//! Construction de l'interface à partir de l'état.

use crate::app::{
    App, Message, NEW_TITLE_INPUT, PALETTE_INPUT, Project, Screen, Space, Welcome,
    balloon_input_id, balloon_kind_label, kind_description, kind_label, layout_label,
};
use crate::page_view::{BalloonActions, PageView, Part};
use crate::theme::{self, FONT_BOLD, FONT_SEMIBOLD, size, space, tokens};
use bd_core::{BalloonKind, LayoutTemplate, ProjectKind};
use iced::widget::{
    Column, Space as Gap, button, canvas, center, column, container, mouse_area, opaque, pick_list,
    row, scrollable, stack, text, text_editor, text_input,
};
use iced::{Alignment, Element, Length, Padding};

type El<'a> = Element<'a, Message>;

fn label(s: impl text::IntoFragment<'static>) -> text::Text<'static> {
    text(s).size(size::BODY)
}

fn muted<'a>(s: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(s).size(size::SMALL).color(tokens::TEXT_MUTED)
}

fn heading<'a>(s: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(s).size(size::TITLE).font(FONT_SEMIBOLD)
}

fn section<'a>(s: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(s)
        .size(size::SMALL)
        .font(FONT_SEMIBOLD)
        .color(tokens::TEXT_MUTED)
}

fn btn<'a>(content: impl Into<El<'a>>) -> button::Button<'a, Message> {
    button(content).padding([space::S, space::M])
}

fn hspace() -> Gap {
    iced::widget::space::horizontal()
}

impl App {
    pub fn view(&self) -> El<'_> {
        let screen = match &self.screen {
            Screen::Welcome(w) => welcome(w),
            Screen::Project(p) => project(p),
        };
        let mut layers: Vec<El<'_>> = vec![
            container(screen)
                .style(theme::app_background)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        ];
        if let Some(notice) = &self.notice {
            layers.push(
                container(
                    container(
                        row![
                            text(&notice.text).size(size::BODY),
                            button(text("×").size(size::TITLE))
                                .style(theme::ghost_button)
                                .padding([0.0, space::S])
                                .on_press(Message::DismissNotice),
                        ]
                        .spacing(space::M)
                        .align_y(Alignment::Center),
                    )
                    .padding([space::M, space::L])
                    .max_width(640)
                    .style(theme::notice(notice.kind)),
                )
                .align_bottom(Length::Fill)
                .center_x(Length::Fill)
                .padding(space::XL)
                .into(),
            );
        }
        if self.palette.open {
            layers.push(self.palette_view());
        }
        stack(layers).into()
    }

    fn palette_view(&self) -> El<'_> {
        let entries = self.palette_entries();
        let matches = self.palette_matches();
        let rows: Vec<El<'_>> = matches
            .iter()
            .take(12)
            .enumerate()
            .map(|(rank, &i)| {
                let entry = &entries[i];
                button(
                    row![label(entry.label.clone()), hspace(), muted(entry.hint),]
                        .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([space::S, space::M])
                .style(theme::palette_row(rank == self.palette.selected))
                .on_press(Message::PaletteRun(i))
                .into()
            })
            .collect();
        let list: El<'_> = if rows.is_empty() {
            container(muted("Aucune action ne correspond."))
                .padding(space::M)
                .into()
        } else {
            Column::from_vec(rows).spacing(2).width(Length::Fill).into()
        };
        let panel = container(column![
            text_input(
                "Rechercher une action, une planche, un personnage…",
                &self.palette.query
            )
            .id(PALETTE_INPUT)
            .on_input(Message::PaletteQuery)
            .on_submit(Message::PaletteRunSelected)
            .size(size::TITLE)
            .padding(space::M)
            .style(theme::palette_input),
            container(Gap::new().height(1))
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(tokens::BORDER.into()),
                    ..Default::default()
                }),
            container(list).padding(space::S),
            container(muted(
                "↑ ↓ pour choisir · Entrée pour lancer · Échap pour fermer"
            ))
            .padding([space::S, space::M]),
        ])
        .width(620)
        .style(theme::palette_box);

        opaque(
            mouse_area(
                container(
                    mouse_area(panel).on_press(Message::PaletteQuery(self.palette.query.clone())),
                )
                .center_x(Length::Fill)
                .padding(Padding {
                    top: 96.0,
                    ..Padding::ZERO
                })
                .height(Length::Fill)
                .style(theme::overlay_scrim),
            )
            .on_press(Message::ClosePalette),
        )
    }
}

// --- Accueil -------------------------------------------------------------------

fn welcome(w: &Welcome) -> El<'_> {
    let hero = column![
        text("BD Maker").size(size::DISPLAY).font(FONT_BOLD),
        text("Racontez votre histoire, l'IA la met en cases.")
            .size(size::TITLE)
            .color(tokens::TEXT_MUTED),
    ]
    .spacing(space::S);

    let kinds = row(ProjectKind::ALL.into_iter().map(|kind| {
        button(
            column![
                text(kind_label(kind)).size(size::BODY).font(FONT_SEMIBOLD),
                muted(kind_description(kind)),
            ]
            .spacing(space::XS),
        )
        .width(Length::Fill)
        .height(84)
        .padding(space::M)
        .style(theme::card_button(w.new_kind == kind))
        .on_press(Message::NewKindSelected(kind))
        .into()
    }))
    .spacing(space::M);

    let create = container(
        column![
            heading("Nouveau projet"),
            text_input(
                "Titre de votre BD (par ex. « Les vacances de Mamie »)",
                &w.new_title
            )
            .id(NEW_TITLE_INPUT)
            .on_input(Message::NewTitleChanged)
            .on_submit(Message::CreateProject)
            .padding(space::M)
            .size(size::BODY)
            .style(theme::input),
            kinds,
            row![
                hspace(),
                btn(text("Créer le projet").font(FONT_SEMIBOLD))
                    .style(theme::primary_button)
                    .on_press(Message::CreateProject),
            ],
        ]
        .spacing(space::L),
    )
    .padding(space::XL)
    .style(theme::card);

    let recent_list: El<'_> = if w.recent.items.is_empty() {
        muted("Vos projets apparaîtront ici.").into()
    } else {
        Column::with_children(w.recent.items.iter().map(|r| {
            row![
                button(
                    column![
                        text(&r.title).size(size::BODY).font(FONT_SEMIBOLD),
                        muted(r.path.display().to_string()),
                    ]
                    .spacing(2),
                )
                .width(Length::Fill)
                .padding([space::S, space::M])
                .style(theme::ghost_button)
                .on_press(Message::OpenRecent(r.path.clone())),
                button(muted("Retirer"))
                    .style(theme::ghost_button)
                    .padding([space::XS, space::S])
                    .on_press(Message::ForgetRecent(r.path.clone())),
            ]
            .align_y(Alignment::Center)
            .into()
        }))
        .spacing(space::XS)
        .into()
    };

    let recent = container(
        column![
            row![
                heading("Projets récents"),
                hspace(),
                btn(label("Ouvrir…"))
                    .style(theme::secondary_button)
                    .on_press(Message::OpenDialog),
            ]
            .align_y(Alignment::Center),
            scrollable(recent_list).height(Length::Fill),
        ]
        .spacing(space::L),
    )
    .padding(space::XL)
    .height(Length::Fill)
    .style(theme::card);

    let footer = row![
        muted("Ctrl+K : palette de commandes"),
        hspace(),
        muted(concat!(
            "Version ",
            env!("CARGO_PKG_VERSION"),
            " · Apache 2.0"
        )),
    ];

    center(
        column![
            hero,
            row![
                container(create).width(Length::FillPortion(3)),
                container(recent).width(Length::FillPortion(2)).height(360),
            ]
            .spacing(space::XL),
            footer,
        ]
        .spacing(space::XXL)
        .max_width(1100),
    )
    .padding(space::XXL)
    .into()
}

// --- Projet ---------------------------------------------------------------------

fn project(p: &Project) -> El<'_> {
    let doc = p.doc();
    let tabs = row(Space::ALL.into_iter().map(|s| {
        button(text(s.label()).size(size::BODY).font(FONT_SEMIBOLD))
            .padding([space::S, space::L])
            .style(theme::tab_button(p.space == s))
            .on_press(Message::SwitchSpace(s))
            .into()
    }))
    .spacing(space::XS);

    let undo = button(label("Annuler"))
        .padding([space::S, space::M])
        .style(theme::ghost_button)
        .on_press_maybe(p.editor.can_undo().then_some(Message::Undo));
    let redo = button(label("Rétablir"))
        .padding([space::S, space::M])
        .style(theme::ghost_button)
        .on_press_maybe(p.editor.can_redo().then_some(Message::Redo));

    let top = container(
        row![
            row![
                button(text("← Projets").font(FONT_SEMIBOLD).size(size::BODY))
                    .style(theme::ghost_button)
                    .padding([space::S, space::M])
                    .on_press(Message::CloseProject),
                text(&doc.meta.title)
                    .size(size::BODY)
                    .color(tokens::TEXT_MUTED),
            ]
            .spacing(space::S)
            .align_y(Alignment::Center)
            .width(Length::Fill),
            tabs,
            row![
                hspace(),
                muted("Enregistré automatiquement"),
                undo,
                redo,
                btn(label("Ctrl+K"))
                    .style(theme::secondary_button)
                    .on_press(Message::TogglePalette),
            ]
            .spacing(space::S)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .align_y(Alignment::Center),
    )
    .padding([space::S, space::M])
    .style(theme::panel);

    let center: El<'_> = match p.space {
        Space::Write => write_space(p),
        Space::Breakdown => breakdown_space(p),
        Space::Layout => layout_space(p),
    };

    column![
        top,
        row![
            pages_sidebar(p),
            container(center).width(Length::Fill).height(Length::Fill),
            inspector(p),
        ]
        .height(Length::Fill),
    ]
    .into()
}

fn pages_sidebar(p: &Project) -> El<'_> {
    let doc = p.doc();
    let ratio = doc.meta.format.height_mm / doc.meta.format.width_mm;
    let thumb_w = 104.0;
    let mut items = Column::new().spacing(space::M).align_x(Alignment::Center);
    for (i, page) in doc.pages().enumerate() {
        let selected = page.id == p.page;
        items = items.push(
            button(
                column![
                    canvas(PageView::<Message> {
                        doc,
                        page: page.id,
                        selected: None,
                        thumbnail: true,
                        on_select: None,
                        images: Some(&p.images),
                        part: Part::All,
                        balloon: None,
                        balloon_actions: None,
                    })
                    .width(thumb_w)
                    .height(thumb_w * ratio),
                    muted(format!("Planche {}", i + 1)),
                ]
                .spacing(space::XS)
                .align_x(Alignment::Center),
            )
            .padding(space::S)
            .style(theme::card_button(selected))
            .on_press(Message::SelectPage(page.id)),
        );
    }
    container(
        column![
            row![
                section("PLANCHES"),
                hspace(),
                muted(format!("{}", doc.page_count()))
            ]
            .padding([0.0, space::XS]),
            scrollable(items.width(Length::Fill)).height(Length::Fill),
            btn(label("+ Planche"))
                .width(Length::Fill)
                .style(theme::secondary_button)
                .on_press(Message::AddPage),
        ]
        .spacing(space::M),
    )
    .width(152)
    .height(Length::Fill)
    .padding(space::M)
    .style(theme::panel)
    .into()
}

fn write_space(p: &Project) -> El<'_> {
    let doc = p.doc();
    let number = doc.page_number(p.page).unwrap_or(1);
    let body = column![
        column![
            section("TITRE"),
            text_input("Titre de l'album", &doc.meta.title)
                .on_input(Message::SetTitle)
                .padding(space::M)
                .size(size::HEADLINE)
                .font(FONT_BOLD)
                .style(theme::input),
        ]
        .spacing(space::S),
        column![
            section("SYNOPSIS"),
            muted("L'histoire en quelques phrases. En phase 3, l'assistant scénario pourra le proposer."),
            text_editor(&p.synopsis)
                .placeholder("Il était une fois…")
                .on_action(Message::SynopsisEdited)
                .height(140)
                .padding(space::M)
                .size(size::BODY)
                .style(theme::editor),
        ]
        .spacing(space::S),
        column![
            section(format!("SCRIPT DE LA PLANCHE {number}")),
            muted("Ce qui se passe sur cette planche, case par case. Planche suivante : Page↓."),
            text_editor(&p.page_script)
                .placeholder("Case 1 : plan large sur la plage. Mamie arrive avec son parasol…")
                .on_action(Message::PageScriptEdited)
                .height(320)
                .padding(space::M)
                .size(size::BODY)
                .style(theme::editor),
        ]
        .spacing(space::S),
    ]
    .spacing(space::XL)
    .max_width(820);
    scrollable(container(body).center_x(Length::Fill).padding(space::XXL)).into()
}

fn breakdown_space(p: &Project) -> El<'_> {
    let doc = p.doc();
    let Some(page) = doc.page(p.page) else {
        return center(muted("Aucune planche")).into();
    };
    let number = doc.page_number(p.page).unwrap_or(1);
    let mut list = Column::new().spacing(space::M);
    for (i, panel) in page.panels.iter().enumerate() {
        let selected = p.panel == Some(panel.id);
        let names: Vec<&str> = panel
            .characters
            .iter()
            .filter_map(|c| doc.character(*c).map(|c| c.name.as_str()))
            .collect();
        list = list.push(
            button(
                row![
                    container(text(format!("{}", i + 1)).size(size::TITLE).font(FONT_BOLD))
                        .width(36)
                        .center_x(36),
                    column![
                        text_input("Que voit-on dans cette case ?", &panel.script)
                            .on_input(move |s| Message::PanelScriptChanged(panel.id, s))
                            .padding(space::S)
                            .size(size::BODY)
                            .style(theme::input),
                        muted(if names.is_empty() {
                            "Aucun personnage".to_owned()
                        } else {
                            names.join(", ")
                        }),
                    ]
                    .spacing(space::XS),
                ]
                .spacing(space::M)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(space::M)
            .style(theme::card_button(selected))
            .on_press(Message::SelectPanel(Some(panel.id))),
        );
    }
    let body = column![
        row![
            heading(format!("Découpage de la planche {number}")),
            hspace(),
            muted(format!("{} cases", page.panels.len())),
        ]
        .align_y(Alignment::Center),
        muted("Décrivez chaque case en une phrase. En phase 3, l'IA proposera ce découpage à partir du script."),
        list,
    ]
    .spacing(space::L)
    .max_width(820);
    scrollable(container(body).center_x(Length::Fill).padding(space::XXL)).into()
}

fn layout_space(p: &Project) -> El<'_> {
    let layer = |part| {
        canvas(PageView {
            doc: p.doc(),
            page: p.page,
            selected: p.panel,
            thumbnail: false,
            on_select: Some(Message::SelectPanel),
            images: Some(&p.images),
            part,
            balloon: p.balloon,
            balloon_actions: (part == Part::Overlay).then_some(BalloonActions {
                select: Message::SelectBalloon,
                moved: Message::MoveBalloon,
                aimed: Message::AimBalloonTail,
            }),
        })
        .width(Length::Fill)
        .height(Length::Fill)
    };
    container(iced::widget::stack![
        layer(Part::Base),
        layer(Part::Overlay)
    ])
    .style(theme::canvas_area)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// Type de bulle affiché dans la liste déroulante.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct KindChoice(BalloonKind);

impl std::fmt::Display for KindChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(balloon_kind_label(self.0))
    }
}

const KINDS: [KindChoice; 11] = {
    let mut out = [KindChoice(BalloonKind::Speech); 11];
    let mut i = 0;
    while i < 11 {
        out[i] = KindChoice(BalloonKind::ALL[i]);
        i += 1;
    }
    out
};

/// Bulles proposées dans « + Autre bulle… » (les plus courantes ont leur bouton).
const MORE_KINDS: [KindChoice; 6] = [
    KindChoice(BalloonKind::Whisper),
    KindChoice(BalloonKind::Boxed),
    KindChoice(BalloonKind::Radio),
    KindChoice(BalloonKind::Shaky),
    KindChoice(BalloonKind::Icy),
    KindChoice(BalloonKind::Monster),
];

/// Couleurs proposées : fond de la bulle, ou lettres d'une onomatopée.
const BALLOON_COLORS: [(Option<[u8; 3]>, &str); 6] = [
    (None, "Par défaut"),
    (Some([255, 241, 168]), "Jaune"),
    (Some([255, 214, 222]), "Rose"),
    (Some([206, 232, 255]), "Bleu"),
    (Some([214, 244, 208]), "Vert"),
    (Some([36, 34, 44]), "Noir"),
];
const SFX_COLORS: [(Option<[u8; 3]>, &str); 6] = [
    (None, "Jaune"),
    (Some([236, 64, 52]), "Rouge"),
    (Some([255, 140, 26]), "Orange"),
    (Some([64, 150, 236]), "Bleu"),
    (Some([92, 196, 84]), "Vert"),
    (Some([250, 248, 240]), "Blanc"),
];

/// Rangée de pastilles de couleur pour une bulle.
fn color_swatches<'a>(b: &bd_core::Balloon) -> El<'a> {
    let id = b.id;
    let palette = if b.kind == BalloonKind::Sfx {
        &SFX_COLORS
    } else {
        &BALLOON_COLORS
    };
    let default = match b.kind {
        BalloonKind::Sfx => [255, 214, 64],
        BalloonKind::Caption => [255, 236, 170],
        BalloonKind::Icy => [226, 242, 252],
        BalloonKind::Monster => [24, 18, 26],
        _ => [255, 255, 255],
    };
    let current = b.color;
    iced::widget::Row::with_children(palette.iter().map(|&(color, _name)| {
        let [r, g, bl] = color.unwrap_or(default);
        let chosen = current == color;
        button(Gap::new().width(18).height(18))
            .padding(0)
            .style(move |_t, status| {
                let hover = matches!(status, button::Status::Hovered);
                button::Style {
                    background: Some(iced::Color::from_rgb8(r, g, bl).into()),
                    border: iced::Border {
                        color: if chosen {
                            tokens::ACCENT
                        } else if hover {
                            tokens::TEXT
                        } else {
                            tokens::BORDER
                        },
                        width: if chosen { 2.5 } else { 1.0 },
                        radius: 9.0.into(),
                    },
                    ..button::Style::default()
                }
            })
            .on_press(Message::BalloonColorChanged(id, color))
            .into()
    }))
    .spacing(space::XS)
    .align_y(Alignment::Center)
    .into()
}

/// Bulles de la case : ajout, texte, type, suppression. Le déplacement et la queue se
/// règlent à la souris sur la planche.
fn balloons_section<'a>(p: &'a Project, panel: &'a bd_core::Panel) -> El<'a> {
    let add = |kind: BalloonKind, name: &'static str| {
        btn(label(name))
            .padding([space::XS, space::S])
            .style(theme::secondary_button)
            .on_press(Message::AddBalloon(kind))
    };
    let mut list = Column::new().spacing(space::S);
    for b in &panel.balloons {
        let id = b.id;
        let selected = p.balloon == Some(id);
        let card = column![
            row![
                pick_list(
                    &KINDS[..],
                    Some(KindChoice(b.kind)),
                    move |k: KindChoice| { Message::BalloonKindChanged(id, k.0) }
                )
                .text_size(size::SMALL)
                .padding([space::XS, space::S])
                .width(Length::Fill),
                btn(label("✕"))
                    .padding([space::XS, space::S])
                    .style(theme::ghost_button)
                    .on_press(Message::DeleteBalloon(id)),
            ]
            .spacing(space::XS)
            .align_y(Alignment::Center),
            text_input("Texte de la bulle", &b.text)
                .id(balloon_input_id(id))
                .on_input(move |s| Message::BalloonTextChanged(id, s))
                .padding(space::S)
                .size(size::BODY)
                .style(theme::input),
            color_swatches(b),
        ]
        .spacing(space::XS);
        list = list.push(
            button(card)
                .padding(space::S)
                .width(Length::Fill)
                .style(theme::card_button(selected))
                .on_press(Message::SelectBalloon(Some(id))),
        );
    }
    column![
        section("BULLES"),
        list,
        row![
            add(BalloonKind::Speech, "+ Parole"),
            add(BalloonKind::Shout, "+ Cri"),
            add(BalloonKind::Thought, "+ Pensée"),
        ]
        .spacing(space::XS),
        row![
            add(BalloonKind::Caption, "+ Récitatif"),
            add(BalloonKind::Sfx, "+ Onomatopée"),
        ]
        .spacing(space::XS),
        pick_list(&MORE_KINDS[..], None::<KindChoice>, |k: KindChoice| {
            Message::AddBalloon(k.0)
        })
        .placeholder("+ Autre bulle…")
        .text_size(size::SMALL)
        .padding([space::XS, space::S])
        .width(Length::Fill),
        muted("Sur la planche : glissez une bulle pour la déplacer, et le rond au bout de sa queue pour viser le personnage. Les pastilles changent la couleur du fond (ou des lettres d'une onomatopée)."),
    ]
    .spacing(space::S)
    .into()
}

/// Dessin de la case par l'IA (OpenRouter), ou saisie de la clé si elle manque.
fn illustration_section<'a>(
    p: &'a Project,
    id: bd_core::PanelId,
    panel: &'a bd_core::Panel,
) -> El<'a> {
    let body: El<'a> = if p.ai_key.is_none() {
        column![
            muted("Pour dessiner les cases, collez votre clé OpenRouter (openrouter.ai, rubrique Keys). Elle reste sur cet ordinateur."),
            text_input("sk-or-…", &p.key_draft)
                .secure(true)
                .on_input(Message::KeyDraftChanged)
                .on_submit(Message::SaveKey)
                .padding(space::S)
                .size(size::BODY)
                .style(theme::input),
            btn(label("Enregistrer la clé"))
                .width(Length::Fill)
                .style(theme::secondary_button)
                .on_press_maybe((!p.key_draft.trim().is_empty()).then_some(Message::SaveKey)),
        ]
        .spacing(space::S)
        .into()
    } else if p.drawing.contains(&id) {
        column![
            btn(label("Dessin en cours…"))
                .width(Length::Fill)
                .style(theme::primary_button),
            muted("Une vingtaine de secondes. Vous pouvez continuer à travailler."),
        ]
        .spacing(space::S)
        .into()
    } else {
        let can = !panel.script.trim().is_empty();
        column![
            btn(label(if panel.image.is_some() { "Redessiner cette case" } else { "Dessiner cette case" }))
                .width(Length::Fill)
                .style(theme::primary_button)
                .on_press_maybe(can.then_some(Message::DrawPanel(id))),
            muted(if can {
                "L'IA dessine la description, les personnages cochés et le style de l'album, au format de la case."
            } else {
                "Décrivez d'abord ce qu'on voit dans la case."
            }),
        ]
        .spacing(space::S)
        .into()
    };
    column![section("ILLUSTRATION"), body]
        .spacing(space::S)
        .into()
}

/// Inspecteur contextuel : il change selon la sélection (case, planche).
fn inspector(p: &Project) -> El<'_> {
    let doc = p.doc();
    let content: El<'_> = match (
        p.space,
        p.panel.and_then(|id| doc.panel(id).map(|c| (id, c))),
    ) {
        (Space::Write, _) => characters_inspector(p),
        (_, Some((id, panel))) => {
            let number = doc.locate_panel(id).map_or(0, |(_, i)| i + 1);
            let chips = Column::with_children(doc.characters.iter().map(|c| {
                let on = panel.characters.contains(&c.id);
                button(label(format!("{} {}", if on { "✓" } else { "+" }, c.name)))
                    .width(Length::Fill)
                    .padding([space::XS, space::M])
                    .style(theme::tab_button(on))
                    .on_press(Message::TogglePanelCharacter(id, c.id))
                    .into()
            }))
            .spacing(space::XS);
            column![
                heading(format!("Case {number}")),
                column![
                    section("DESCRIPTION"),
                    text_input("Que voit-on ?", &panel.script)
                        .on_input(move |s| Message::PanelScriptChanged(id, s))
                        .padding(space::S)
                        .size(size::BODY)
                        .style(theme::input),
                ]
                .spacing(space::S),
                column![
                    section("PERSONNAGES PRÉSENTS"),
                    if doc.characters.is_empty() {
                        El::from(muted("Ajoutez des personnages dans l'espace Écrire."))
                    } else {
                        chips.into()
                    },
                ]
                .spacing(space::S),
                illustration_section(p, id, panel),
                balloons_section(p, panel),
                column![
                    section("DÉCOUPAGE"),
                    row![
                        btn(label("Couper ⇆"))
                            .width(Length::Fill)
                            .style(theme::secondary_button)
                            .on_press(Message::SplitPanel { vertical: true }),
                        btn(label("Couper ⇅"))
                            .width(Length::Fill)
                            .style(theme::secondary_button)
                            .on_press(Message::SplitPanel { vertical: false }),
                    ]
                    .spacing(space::S),
                    btn(label("Supprimer la case"))
                        .width(Length::Fill)
                        .style(theme::danger_button)
                        .on_press(Message::DeletePanel),
                ]
                .spacing(space::S),
            ]
            .spacing(space::XL)
            .into()
        }
        (_, None) => page_inspector(p),
    };
    container(
        scrollable(container(content).padding(Padding::ZERO.right(space::M))).height(Length::Fill),
    )
    .width(280)
    .height(Length::Fill)
    .padding(space::L)
    .style(theme::panel)
    .into()
}

fn page_inspector(p: &Project) -> El<'_> {
    let doc = p.doc();
    let number = doc.page_number(p.page).unwrap_or(1);
    let ratio = doc.meta.format.height_mm / doc.meta.format.width_mm;
    let templates = LayoutTemplate::ALL
        .chunks(2)
        .map(|pair| {
            row(pair.iter().map(|&layout| {
                let mut preview = bd_core::Document::new("aperçu", doc.meta.kind);
                preview.meta.format = doc.meta.format;
                let page = bd_core::Page::with_layout(&doc.meta.format, layout);
                let id = page.id;
                preview.chapters[0].pages = vec![page];
                button(
                    column![
                        canvas(PageThumb {
                            doc: preview,
                            page: id
                        })
                        .width(56)
                        .height(56.0 * ratio),
                        muted(layout_label(layout)),
                    ]
                    .spacing(space::XS)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(space::S)
                .style(theme::card_button(false))
                .on_press(Message::ApplyLayout(layout))
                .into()
            }))
            .spacing(space::S)
            .into()
        })
        .collect::<Vec<El<'_>>>();
    column![
        heading(format!("Planche {number}")),
        muted("Cliquez sur une case pour la modifier."),
        column![
            section("GABARIT"),
            Column::from_vec(templates)
                .spacing(space::S)
                .width(Length::Fill)
        ]
        .spacing(space::S),
        column![
            section("ILLUSTRATION"),
            btn(label("Dessiner les cases vides (IA)"))
                .width(Length::Fill)
                .style(theme::secondary_button)
                .on_press(Message::DrawEmptyPanels),
            muted("Chaque case vide est dessinée au format de son cadre."),
        ]
        .spacing(space::S),
        column![
            section("ORDRE"),
            row![
                btn(label("← Avant"))
                    .width(Length::Fill)
                    .style(theme::secondary_button)
                    .on_press(Message::MovePage(-1)),
                btn(label("Après →"))
                    .width(Length::Fill)
                    .style(theme::secondary_button)
                    .on_press(Message::MovePage(1)),
            ]
            .spacing(space::S),
            btn(label("Supprimer la planche"))
                .width(Length::Fill)
                .style(theme::danger_button)
                .on_press(Message::DeletePage),
        ]
        .spacing(space::S),
    ]
    .spacing(space::XL)
    .into()
}

fn characters_inspector(p: &Project) -> El<'_> {
    let doc = p.doc();
    let list = Column::with_children(doc.characters.iter().map(|c| {
        let id = c.id;
        container(
            column![
                row![
                    text_input("Nom", &c.name)
                        .on_input(move |s| Message::CharacterNameChanged(id, s))
                        .padding(space::S)
                        .size(size::BODY)
                        .font(FONT_SEMIBOLD)
                        .style(theme::input),
                    button(muted("Retirer"))
                        .style(theme::ghost_button)
                        .padding([space::XS, space::S])
                        .on_press(Message::RemoveCharacter(id)),
                ]
                .spacing(space::S)
                .align_y(Alignment::Center),
                text_input("Apparence, caractère…", &c.description)
                    .on_input(move |s| Message::CharacterDescriptionChanged(id, s))
                    .padding(space::S)
                    .size(size::SMALL)
                    .style(theme::input),
            ]
            .spacing(space::S),
        )
        .padding(space::M)
        .style(theme::card)
        .into()
    }))
    .spacing(space::M);
    column![
        heading("Personnages"),
        muted("Le casting de votre histoire. En phase 4, l'IA dessinera chacun d'eux."),
        list,
        btn(label("+ Ajouter un personnage"))
            .width(Length::Fill)
            .style(theme::secondary_button)
            .on_press(Message::AddCharacter),
    ]
    .spacing(space::L)
    .into()
}

/// Vignette de gabarit (document jetable possédé par le widget).
struct PageThumb {
    doc: bd_core::Document,
    page: bd_core::PageId,
}

impl canvas::Program<Message> for PageThumb {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        theme: &iced::Theme,
        bounds: iced::Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        PageView::<Message> {
            doc: &self.doc,
            page: self.page,
            selected: None,
            thumbnail: true,
            on_select: None,
            images: None,
            part: Part::All,
            balloon: None,
            balloon_actions: None,
        }
        .draw(
            &crate::page_view::Drag::default(),
            renderer,
            theme,
            bounds,
            cursor,
        )
    }
}
