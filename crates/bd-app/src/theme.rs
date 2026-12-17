//! Design system maison : jetons de couleur, espacements (multiples de 4), typographie.
//!
//! Interface sombre et neutre pour ne pas concurrencer les couleurs des planches.

use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Font, Shadow, Theme, Vector, color, font};

pub const INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
pub const INTER_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");
pub const INTER_BOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-Bold.ttf");

pub const FONT: Font = Font::with_name("Inter");
pub const FONT_SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..FONT
};
pub const FONT_BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..FONT
};

/// Jetons de couleur.
pub mod tokens {
    use super::{Color, color};

    pub const BG: Color = color!(0x15161a);
    pub const SURFACE: Color = color!(0x1d1f24);
    pub const SURFACE_RAISED: Color = color!(0x25282e);
    pub const SURFACE_HOVER: Color = color!(0x2d3038);
    pub const BORDER: Color = color!(0x34373f);
    pub const TEXT: Color = color!(0xeceef2);
    pub const TEXT_MUTED: Color = color!(0x9a9fa9);
    pub const TEXT_FAINT: Color = color!(0x6b707a);
    pub const ACCENT: Color = color!(0xf4b13e);
    pub const ACCENT_HOVER: Color = color!(0xffc35c);
    pub const ON_ACCENT: Color = color!(0x1a1306);
    pub const DANGER: Color = color!(0xe5534b);
    pub const SUCCESS: Color = color!(0x4cb782);
    pub const PAPER: Color = color!(0xfbfaf7);
    pub const INK: Color = color!(0x17171a);
    pub const CANVAS_BG: Color = color!(0x101114);
}

/// Espacements (multiples de 4 px).
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

/// Tailles de texte.
pub mod size {
    pub const SMALL: f32 = 12.0;
    pub const BODY: f32 = 14.0;
    pub const TITLE: f32 = 18.0;
    pub const HEADLINE: f32 = 28.0;
    pub const DISPLAY: f32 = 40.0;
}

pub const RADIUS: f32 = 8.0;

pub fn theme() -> Theme {
    use tokens::{ACCENT, BG, DANGER, SUCCESS, TEXT};
    Theme::custom(
        "BD Maker sombre",
        iced::theme::Palette {
            background: BG,
            text: TEXT,
            primary: ACCENT,
            success: SUCCESS,
            warning: ACCENT,
            danger: DANGER,
        },
    )
}

fn border(color: Color, radius: f32) -> Border {
    Border {
        color,
        width: 1.0,
        radius: radius.into(),
    }
}

// --- Conteneurs ------------------------------------------------------------

pub fn app_background(_: &Theme) -> container::Style {
    container::Style {
        background: Some(tokens::BG.into()),
        text_color: Some(tokens::TEXT),
        ..Default::default()
    }
}

pub fn panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(tokens::SURFACE.into()),
        border: border(tokens::BORDER, 0.0),
        ..Default::default()
    }
}

pub fn card(_: &Theme) -> container::Style {
    container::Style {
        background: Some(tokens::SURFACE.into()),
        border: border(tokens::BORDER, RADIUS * 1.5),
        ..Default::default()
    }
}

pub fn canvas_area(_: &Theme) -> container::Style {
    container::Style {
        background: Some(tokens::CANVAS_BG.into()),
        ..Default::default()
    }
}

pub fn overlay_scrim(_: &Theme) -> container::Style {
    container::Style {
        background: Some(
            Color {
                a: 0.55,
                ..Color::BLACK
            }
            .into(),
        ),
        ..Default::default()
    }
}

pub fn palette_box(_: &Theme) -> container::Style {
    container::Style {
        background: Some(tokens::SURFACE_RAISED.into()),
        border: border(tokens::BORDER, RADIUS * 1.5),
        shadow: Shadow {
            color: Color {
                a: 0.5,
                ..Color::BLACK
            },
            offset: Vector::new(0.0, 12.0),
            blur_radius: 32.0,
        },
        ..Default::default()
    }
}

pub fn notice(kind: NoticeKind) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let accent = match kind {
            NoticeKind::Info => tokens::SUCCESS,
            NoticeKind::Error => tokens::DANGER,
        };
        container::Style {
            background: Some(tokens::SURFACE_RAISED.into()),
            border: border(accent, RADIUS),
            text_color: Some(tokens::TEXT),
            shadow: Shadow {
                color: Color {
                    a: 0.4,
                    ..Color::BLACK
                },
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Error,
}

// --- Boutons ---------------------------------------------------------------

pub fn primary_button(_: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => tokens::ACCENT_HOVER,
        button::Status::Disabled => Color {
            a: 0.35,
            ..tokens::ACCENT
        },
        button::Status::Active => tokens::ACCENT,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: tokens::ON_ACCENT,
        border: border(Color::TRANSPARENT, RADIUS),
        ..Default::default()
    }
}

pub fn secondary_button(_: &Theme, status: button::Status) -> button::Style {
    let (bg, text) = match status {
        button::Status::Hovered | button::Status::Pressed => (tokens::SURFACE_HOVER, tokens::TEXT),
        button::Status::Disabled => (tokens::SURFACE, tokens::TEXT_FAINT),
        button::Status::Active => (tokens::SURFACE_RAISED, tokens::TEXT),
    };
    button::Style {
        background: Some(bg.into()),
        text_color: text,
        border: border(tokens::BORDER, RADIUS),
        ..Default::default()
    }
}

pub fn ghost_button(_: &Theme, status: button::Status) -> button::Style {
    let (bg, text) = match status {
        button::Status::Hovered | button::Status::Pressed => {
            (Some(Background::from(tokens::SURFACE_HOVER)), tokens::TEXT)
        }
        button::Status::Disabled => (None, tokens::TEXT_FAINT),
        button::Status::Active => (None, tokens::TEXT_MUTED),
    };
    button::Style {
        background: bg,
        text_color: text,
        border: border(Color::TRANSPARENT, RADIUS),
        ..Default::default()
    }
}

pub fn danger_button(_: &Theme, status: button::Status) -> button::Style {
    let text = match status {
        button::Status::Disabled => tokens::TEXT_FAINT,
        _ => tokens::DANGER,
    };
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => Some(
            Color {
                a: 0.12,
                ..tokens::DANGER
            }
            .into(),
        ),
        _ => None,
    };
    button::Style {
        background: bg,
        text_color: text,
        border: border(
            Color {
                a: 0.4,
                ..tokens::DANGER
            },
            RADIUS,
        ),
        ..Default::default()
    }
}

/// Onglet d'espace (Écrire / Découper / Mettre en planche) ou élément de liste sélectionnable.
pub fn tab_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if selected {
            Some(tokens::SURFACE_HOVER.into())
        } else if hovered {
            Some(tokens::SURFACE_RAISED.into())
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: if selected {
                tokens::TEXT
            } else {
                tokens::TEXT_MUTED
            },
            border: border(
                if selected {
                    tokens::BORDER
                } else {
                    Color::TRANSPARENT
                },
                RADIUS,
            ),
            ..Default::default()
        }
    }
}

/// Carte cliquable (choix du genre, projet récent, vignette de planche).
pub fn card_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(
                if hovered {
                    tokens::SURFACE_HOVER
                } else {
                    tokens::SURFACE_RAISED
                }
                .into(),
            ),
            text_color: tokens::TEXT,
            border: Border {
                color: if selected {
                    tokens::ACCENT
                } else {
                    tokens::BORDER
                },
                width: if selected { 2.0 } else { 1.0 },
                radius: (RADIUS * 1.5).into(),
            },
            ..Default::default()
        }
    }
}

/// Ligne de la palette de commandes.
pub fn palette_row(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: (selected || hovered).then(|| {
                if selected {
                    Color {
                        a: 0.16,
                        ..tokens::ACCENT
                    }
                } else {
                    tokens::SURFACE_HOVER
                }
                .into()
            }),
            text_color: tokens::TEXT,
            border: border(Color::TRANSPARENT, RADIUS - 2.0),
            ..Default::default()
        }
    }
}

// --- Champs ----------------------------------------------------------------

pub fn input(_: &Theme, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: tokens::BG.into(),
        border: border(
            if focused {
                tokens::ACCENT
            } else {
                tokens::BORDER
            },
            RADIUS,
        ),
        icon: tokens::TEXT_MUTED,
        placeholder: tokens::TEXT_FAINT,
        value: tokens::TEXT,
        selection: Color {
            a: 0.35,
            ..tokens::ACCENT
        },
    }
}

/// Champ sans bordure pour la palette de commandes.
pub fn palette_input(_: &Theme, _status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: border(Color::TRANSPARENT, 0.0),
        icon: tokens::TEXT_MUTED,
        placeholder: tokens::TEXT_FAINT,
        value: tokens::TEXT,
        selection: Color {
            a: 0.35,
            ..tokens::ACCENT
        },
    }
}

pub fn editor(
    _: &Theme,
    status: iced::widget::text_editor::Status,
) -> iced::widget::text_editor::Style {
    let focused = matches!(status, iced::widget::text_editor::Status::Focused { .. });
    iced::widget::text_editor::Style {
        background: tokens::BG.into(),
        border: border(
            if focused {
                tokens::ACCENT
            } else {
                tokens::BORDER
            },
            RADIUS,
        ),
        placeholder: tokens::TEXT_FAINT,
        value: tokens::TEXT,
        selection: Color {
            a: 0.35,
            ..tokens::ACCENT
        },
    }
}
