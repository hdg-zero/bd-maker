//! Aperçu d'une planche dessiné avec le canvas d'iced.
//!
//! Provisoire : le moteur de planche définitif (wgpu + Vello, tuiles, zoom inertiel)
//! arrive en phase 2. Cet aperçu sert au socle : voir le découpage, sélectionner une case.

use crate::theme::{FONT, FONT_SEMIBOLD, tokens};
use bd_core::{BalloonKind, Document, PageId, PanelId};
use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector, alignment};

pub struct PageView<'a, Message> {
    pub doc: &'a Document,
    pub page: PageId,
    pub selected: Option<PanelId>,
    /// Vignette : pas de texte, pas d'interaction.
    pub thumbnail: bool,
    pub on_select: Option<fn(Option<PanelId>) -> Message>,
    /// Illustrations du projet (absentes pour les vignettes de gabarit).
    pub images: Option<&'a crate::images::ImageCache>,
    /// Partie dessinée. Le canvas d'iced peint les images au-dessus des tracés d'une même
    /// couche : pour mettre les bulles par-dessus les illustrations, on empile deux canvas.
    pub part: Part,
}

/// Ce qu'un [`PageView`] dessine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Tout (vignettes).
    All,
    /// Papier, fond des cases et illustrations.
    Base,
    /// Légendes, bulles, contours et sélection, sans fond.
    Overlay,
}

/// Transformation page (mm) → écran (px) pour une zone donnée.
#[derive(Debug, Clone, Copy)]
struct Fit {
    origin: Point,
    scale: f32,
}

impl Fit {
    fn new(doc: &Document, bounds: Size, padding: f32) -> Self {
        let f = doc.meta.format;
        let avail_w = (bounds.width - 2.0 * padding).max(1.0);
        let avail_h = (bounds.height - 2.0 * padding).max(1.0);
        let scale = (avail_w / f.width_mm).min(avail_h / f.height_mm);
        let w = f.width_mm * scale;
        let h = f.height_mm * scale;
        Self {
            origin: Point::new((bounds.width - w) / 2.0, (bounds.height - h) / 2.0),
            scale,
        }
    }

    fn rect(&self, r: &bd_core::Rect) -> Rectangle {
        Rectangle {
            x: self.origin.x + r.x * self.scale,
            y: self.origin.y + r.y * self.scale,
            width: r.width * self.scale,
            height: r.height * self.scale,
        }
    }

    fn point(&self, p: bd_core::Point) -> Point {
        Point::new(
            self.origin.x + p.x * self.scale,
            self.origin.y + p.y * self.scale,
        )
    }
}

impl<Message> PageView<'_, Message> {
    fn padding(&self) -> f32 {
        if self.thumbnail { 4.0 } else { 32.0 }
    }

    fn panel_at(&self, bounds: Size, position: Point) -> Option<PanelId> {
        let page = self.doc.page(self.page)?;
        let fit = Fit::new(self.doc, bounds, self.padding());
        page.panels
            .iter()
            .rev()
            .find(|p| fit.rect(&p.frame).contains(position))
            .map(|p| p.id)
    }
}

impl<Message> canvas::Program<Message> for PageView<'_, Message> {
    type State = ();

    fn update(
        &self,
        _state: &mut (),
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let on_select = self.on_select?;
        if let iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            let position = cursor.position_in(bounds)?;
            let hit = self.panel_at(bounds.size(), position);
            return Some(canvas::Action::publish(on_select(hit)).and_capture());
        }
        None
    }

    fn mouse_interaction(
        &self,
        _: &(),
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        match cursor.position_in(bounds) {
            Some(p) if self.on_select.is_some() && self.panel_at(bounds.size(), p).is_some() => {
                mouse::Interaction::Pointer
            }
            _ => mouse::Interaction::default(),
        }
    }

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let Some(page) = self.doc.page(self.page) else {
            return vec![frame.into_geometry()];
        };
        let fit = Fit::new(self.doc, bounds.size(), self.padding());
        let paper = fit.rect(&self.doc.meta.format.page_rect());

        let base = self.part != Part::Overlay;
        let overlay = self.part != Part::Base;
        // Ombre portée puis papier.
        if base && !self.thumbnail {
            frame.fill_rectangle(
                paper.position() + Vector::new(0.0, 6.0),
                paper.size(),
                Color {
                    a: 0.35,
                    ..Color::BLACK
                },
            );
        }
        if base {
            frame.fill_rectangle(paper.position(), paper.size(), tokens::PAPER);
            if let Some(cache) = self.images {
                // Planche dessinée par le moteur d'export (images, cases, bulles, lettrage),
                // à 1,5 fois la taille affichée pour rester nette.
                let k = (fit.scale * 1.5).max(0.5);
                let handle = cache.page(self.doc, page, k, !self.thumbnail);
                frame.draw_image(paper, &handle);
            }
        }

        let hovered = if self.thumbnail || self.on_select.is_none() {
            None
        } else {
            cursor
                .position_in(bounds)
                .and_then(|p| self.panel_at(bounds.size(), p))
        };
        let line = if self.thumbnail {
            1.0
        } else {
            (fit.scale * 0.6).clamp(1.5, 3.0)
        };

        for (i, panel) in page.panels.iter().enumerate() {
            let r = fit.rect(&panel.frame);
            let selected = self.selected == Some(panel.id);
            let fill = if panel.image.is_some() {
                Color::from_rgb8(0xd9, 0xdc, 0xe3)
            } else if hovered == Some(panel.id) {
                Color::from_rgb8(0xf3, 0xee, 0xe2)
            } else {
                Color::WHITE
            };
            let has_picture = panel.image.is_some() && self.images.is_some();
            if base && self.images.is_none() {
                frame.fill_rectangle(r.position(), r.size(), fill);
            }
            if !overlay {
                continue;
            }
            if self.images.is_some() && hovered == Some(panel.id) {
                frame.fill_rectangle(
                    r.position(),
                    r.size(),
                    Color {
                        a: 0.12,
                        ..Color::WHITE
                    },
                );
            }

            if !self.thumbnail && !has_picture {
                // Numéro de case et début de description.
                let label = if panel.script.trim().is_empty() {
                    format!("{}", i + 1)
                } else {
                    let excerpt: String = panel.script.chars().take(60).collect();
                    let more = if panel.script.chars().count() > 60 {
                        "…"
                    } else {
                        ""
                    };
                    format!("{} · {excerpt}{more}", i + 1)
                };
                // Pas de `with_clip` : son repère diffère selon le moteur de rendu.
                if r.width > 40.0 && r.height > 24.0 {
                    frame.fill_text(Text {
                        content: label,
                        position: Point::new(r.x + 8.0, r.y + 6.0),
                        max_width: r.width - 16.0,
                        color: Color::from_rgb8(0x8a, 0x8d, 0x96),
                        size: Pixels(12.0),
                        font: FONT,
                        ..Text::default()
                    });
                }
            }

            if self.images.is_none() {
                for balloon in &panel.balloons {
                    draw_balloon(&mut frame, &fit, balloon, self.thumbnail);
                }
            }

            if self.images.is_none() {
                frame.stroke(
                    &Path::rectangle(r.position(), r.size()),
                    Stroke::default().with_width(line).with_color(tokens::INK),
                );
            }
            if selected {
                let grow = if self.thumbnail { 1.0 } else { 3.0 };
                frame.stroke(
                    &Path::rectangle(
                        r.position() - Vector::new(grow, grow),
                        Size::new(r.width + 2.0 * grow, r.height + 2.0 * grow),
                    ),
                    Stroke::default()
                        .with_width(if self.thumbnail { 2.0 } else { 3.0 })
                        .with_color(tokens::ACCENT),
                );
            }
        }

        if page.panels.is_empty() && !self.thumbnail && overlay {
            frame.fill_text(Text {
                content: "Planche vide : choisissez un gabarit à droite".into(),
                position: paper.center(),
                color: tokens::TEXT_FAINT,
                size: Pixels(14.0),
                font: FONT,
                align_x: alignment::Horizontal::Center.into(),
                align_y: alignment::Vertical::Center,
                ..Text::default()
            });
        }

        vec![frame.into_geometry()]
    }
}

fn draw_balloon(frame: &mut Frame, fit: &Fit, balloon: &bd_core::Balloon, thumbnail: bool) {
    let r = fit.rect(&balloon.frame);
    let shape = match balloon.kind {
        BalloonKind::Caption => Path::rectangle(r.position(), r.size()),
        _ => Path::rounded_rectangle(
            r.position(),
            r.size(),
            (r.height / 2.0).min(r.width / 2.0).into(),
        ),
    };
    if let Some(tail) = balloon
        .tail
        .filter(|_| balloon.kind != BalloonKind::Caption)
    {
        let tip = fit.point(tail);
        let c = r.center();
        let half = (r.width.min(r.height) * 0.12).max(2.0);
        let tail_path = Path::new(|b| {
            b.move_to(Point::new(c.x - half, c.y));
            b.line_to(tip);
            b.line_to(Point::new(c.x + half, c.y));
            b.close();
        });
        frame.fill(&tail_path, Color::WHITE);
        frame.stroke(
            &tail_path,
            Stroke::default().with_width(1.0).with_color(tokens::INK),
        );
    }
    let fill = if balloon.kind == BalloonKind::Caption {
        Color::from_rgb8(0xfd, 0xf1, 0xc8)
    } else {
        Color::WHITE
    };
    frame.fill(&shape, fill);
    frame.stroke(
        &shape,
        Stroke::default().with_width(1.2).with_color(tokens::INK),
    );
    if !thumbnail {
        {
            frame.fill_text(Text {
                content: balloon.text.clone(),
                position: r.center(),
                max_width: r.width - 8.0,
                color: tokens::INK,
                size: Pixels((fit.scale * 3.2).clamp(9.0, 16.0)),
                font: FONT_SEMIBOLD,
                align_x: alignment::Horizontal::Center.into(),
                align_y: alignment::Vertical::Center,
                ..Text::default()
            });
        }
    }
}
