//! Rendu d'une planche complète en image : papier, illustrations recadrées dans leurs
//! cases, contours des cases, bulles et lettrage.

use crate::lettering::{Lettering, TextBlock};
use ab_glyph::{Font, OutlineCurve};
use bd_core::{Balloon, BalloonKind, Document, ImageHash, Page, Seg, balloon_shape};
use image::RgbaImage;
use std::sync::Arc;
use tiny_skia::{
    Color, FillRule, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, Rect, SpreadMode, Stroke,
    StrokeDash, Transform,
};

/// Couleur de l'encre.
fn ink_color() -> Color {
    Color::from_rgba8(22, 20, 24, 255)
}
/// Fond des récitatifs.
fn caption() -> Color {
    Color::from_rgba8(255, 236, 170, 255)
}

/// Options de rendu.
#[derive(Debug, Clone, Copy)]
pub struct RenderOptions {
    /// Résolution, en pixels par mm (≈ 11,8 pour 300 dpi).
    pub px_per_mm: f32,
    /// Numéro de page à imprimer en bas (aucun si `None`).
    pub page_number: Option<usize>,
    /// Dessiner le texte des bulles (on l'omet pour les petites vignettes).
    pub lettering: bool,
}

/// Fournit les illustrations décodées par empreinte.
pub trait ImageSource {
    /// L'image décodée, ou `None` si elle est introuvable (la case est alors dessinée vide).
    fn image(&self, hash: &ImageHash) -> Option<Arc<RgbaImage>>;
}

impl<F: Fn(&ImageHash) -> Option<Arc<RgbaImage>>> ImageSource for F {
    fn image(&self, hash: &ImageHash) -> Option<Arc<RgbaImage>> {
        self(hash)
    }
}

/// Dessine une planche.
///
/// # Panics
///
/// Si la page rendue dépasse la taille maximale d'un `Pixmap` (environ 2^31 octets), ce qui
/// suppose une résolution absurde (`px_per_mm` de plusieurs centaines).
pub fn render_page(
    doc: &Document,
    page: &Page,
    images: &dyn ImageSource,
    lettering: &Lettering,
    opts: RenderOptions,
) -> Pixmap {
    let f = doc.meta.format;
    let k = opts.px_per_mm;
    let w = (f.width_mm * k).round().max(1.0) as u32;
    let h = (f.height_mm * k).round().max(1.0) as u32;
    let mut pm = Pixmap::new(w, h).expect("taille de page valide");
    pm.fill(Color::WHITE);
    let ts = Transform::from_scale(k, k);

    // 1. Illustrations (ou fond gris clair pour une case vide).
    for panel in &page.panels {
        let r = &panel.frame;
        let Some(rect) = Rect::from_xywh(r.x, r.y, r.width, r.height) else {
            continue;
        };
        let picture = panel
            .image
            .as_ref()
            .and_then(|layer| images.image(&layer.image).map(|img| (layer, img)));
        if let Some((layer, img)) = picture {
            draw_cover(&mut pm, &img, r, layer.offset, layer.scale, k);
        } else {
            let mut paint = Paint::default();
            paint.set_color_rgba8(236, 237, 241, 255);
            pm.fill_rect(rect, &paint, ts, None);
        }
    }

    // 2. Contours des cases.
    let mut ink = Paint::default();
    ink.set_color(ink_color());
    ink.anti_alias = true;
    let border = Stroke {
        width: 0.55,
        ..Stroke::default()
    };
    for panel in &page.panels {
        let r = &panel.frame;
        if let Some(rect) = Rect::from_xywh(r.x, r.y, r.width, r.height) {
            pm.stroke_path(&PathBuilder::from_rect(rect), &ink, &border, ts, None);
        }
    }

    // 3. Bulles, dans l'ordre (la dernière au-dessus).
    for panel in &page.panels {
        for b in &panel.balloons {
            draw_balloon(&mut pm, b, lettering, ts, opts.lettering);
        }
    }

    // 4. Folio.
    if let Some(n) = opts.page_number.filter(|_| opts.lettering) {
        let block = lettering.layout(BalloonKind::Caption, &n.to_string(), 3.2, 50.0);
        let y = f.height_mm - f.margin_mm / 2.0 - block.height_mm / 2.0;
        draw_text_block(&mut pm, lettering, &block, f.width_mm / 2.0, y, true, ts);
    }
    pm
}

/// Peint `img` dans la case `r` en la remplissant (recadrage centré).
fn draw_cover(
    pm: &mut Pixmap,
    img: &RgbaImage,
    r: &bd_core::Rect,
    offset: bd_core::Point,
    zoom: f32,
    k: f32,
) {
    let (iw, ih) = img.dimensions();
    if iw == 0 || ih == 0 {
        return;
    }
    // Taille de la case en pixels, et échelle « cover ».
    let pw = r.width * k;
    let ph = r.height * k;
    let s = (pw / iw as f32).max(ph / ih as f32) * zoom.max(0.05);
    // Réduction préalable de bonne qualité si l'image est beaucoup plus grande que la case.
    let (src, s) = if s < 0.75 {
        let nw = ((iw as f32) * s).ceil().max(1.0) as u32;
        let nh = ((ih as f32) * s).ceil().max(1.0) as u32;
        let small = image::imageops::resize(img, nw, nh, image::imageops::FilterType::CatmullRom);
        (small, 1.0)
    } else {
        (img.clone(), s)
    };
    let Some(src) = to_pixmap(&src) else { return };
    let dw = src.width() as f32 * s;
    let dh = src.height() as f32 * s;
    let x = r.x * k + (pw - dw) / 2.0 + offset.x * k;
    let y = r.y * k + (ph - dh) / 2.0 + offset.y * k;
    let pattern = Pattern::new(
        src.as_ref(),
        SpreadMode::Pad,
        FilterQuality::Bicubic,
        1.0,
        Transform::from_row(s, 0.0, 0.0, s, x, y),
    );
    let paint = Paint {
        shader: pattern,
        anti_alias: false,
        ..Paint::default()
    };
    if let Some(rect) = Rect::from_xywh(r.x * k, r.y * k, pw, ph) {
        pm.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

fn to_pixmap(img: &RgbaImage) -> Option<Pixmap> {
    let (w, h) = img.dimensions();
    let mut data = img.as_raw().clone();
    // tiny-skia attend des couleurs prémultipliées.
    for px in data.as_chunks_mut::<4>().0 {
        let a = u16::from(px[3]);
        if a < 255 {
            for c in &mut px[..3] {
                *c = ((u16::from(*c) * a + 127) / 255) as u8;
            }
        }
    }
    Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w, h)?)
}

fn path_of(segs: &[Seg]) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    for s in segs {
        match *s {
            Seg::MoveTo(p) => pb.move_to(p.x, p.y),
            Seg::LineTo(p) => pb.line_to(p.x, p.y),
            Seg::QuadTo(c, p) => pb.quad_to(c.x, c.y, p.x, p.y),
            Seg::CubicTo(a, b, p) => pb.cubic_to(a.x, a.y, b.x, b.y, p.x, p.y),
            Seg::Close => pb.close(),
        }
    }
    pb.finish()
}

fn draw_balloon(pm: &mut Pixmap, b: &Balloon, lettering: &Lettering, ts: Transform, text: bool) {
    if b.kind == BalloonKind::Sfx {
        if text {
            draw_sfx(pm, b, lettering, ts);
        }
        return;
    }
    let shape = balloon_shape(b);
    let mut fill = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    fill.set_color(match (b.color, b.kind) {
        (Some([r, g, bl]), _) => Color::from_rgba8(r, g, bl, 255),
        (None, BalloonKind::Caption) => caption(),
        (None, BalloonKind::Icy) => Color::from_rgba8(226, 242, 252, 255),
        (None, BalloonKind::Monster) => Color::from_rgba8(24, 18, 26, 255),
        (None, _) => Color::WHITE,
    });
    let mut ink = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    ink.set_color(match b.kind {
        BalloonKind::Icy => Color::from_rgba8(40, 92, 140, 255),
        _ => ink_color(),
    });
    let mut stroke = Stroke {
        width: match b.kind {
            BalloonKind::Shout | BalloonKind::Monster => 0.45,
            BalloonKind::Shaky => 0.25,
            _ => 0.35,
        },
        line_join: tiny_skia::LineJoin::Round,
        ..Stroke::default()
    };
    if shape.dashed {
        stroke.dash = StrokeDash::new(vec![1.2, 0.9], 0.0);
    }
    for segs in std::iter::once(&shape.outline).chain(shape.extras.iter()) {
        if let Some(path) = path_of(segs) {
            pm.fill_path(&path, &fill, FillRule::Winding, ts, None);
            pm.stroke_path(&path, &ink, &stroke, ts, None);
        }
    }
    if !text || b.text.trim().is_empty() {
        return;
    }
    let tb = shape.text_box;
    let size = crate::lettering::default_size_mm(b.kind);
    let block = lettering.fit(b.kind, &b.text, size, tb.width, tb.height);
    let centered = b.kind != BalloonKind::Caption;
    let x = if centered { tb.center().x } else { tb.x };
    let y = tb.center().y - block.height_mm / 2.0;
    // Lettres claires sur fond sombre (bulle de monstre, ou couleur foncée choisie).
    let dark = match (b.color, b.kind) {
        (Some([r, g, bl]), _) => (u32::from(r) * 3 + u32::from(g) * 6 + u32::from(bl)) < 1100,
        (None, kind) => kind == BalloonKind::Monster,
    };
    let color = match b.kind {
        _ if dark => Color::from_rgba8(250, 248, 240, 255),
        BalloonKind::Icy => Color::from_rgba8(24, 58, 96, 255),
        _ => ink_color(),
    };
    draw_text_colored(pm, lettering, &block, x, y, centered, ts, color, None);
}

/// Onomatopée : grandes lettres colorées cernées de noir, inclinées.
fn draw_sfx(pm: &mut Pixmap, b: &Balloon, lettering: &Lettering, ts: Transform) {
    let f = &b.frame;
    let block = lettering.fit(
        BalloonKind::Sfx,
        &b.text,
        f.height.max(4.0),
        f.width,
        f.height,
    );
    let c = f.center();
    let ts = ts.pre_concat(Transform::from_rotate_at(b.angle, c.x, c.y));
    let [r, g, bl] = b.color.unwrap_or([255, 214, 64]);
    let y = c.y - block.height_mm / 2.0;
    draw_text_colored(
        pm,
        lettering,
        &block,
        c.x,
        y,
        true,
        ts,
        Color::from_rgba8(r, g, bl, 255),
        Some(block.size_mm * 0.14),
    );
}

/// Dessine un bloc de texte ; `x` est le centre (si `centered`) ou le bord gauche,
/// `y` le haut du bloc. Unités : mm.
fn draw_text_block(
    pm: &mut Pixmap,
    lettering: &Lettering,
    block: &TextBlock,
    x: f32,
    y: f32,
    centered: bool,
    ts: Transform,
) {
    draw_text_colored(pm, lettering, block, x, y, centered, ts, ink_color(), None);
}

#[allow(clippy::too_many_arguments)]
fn draw_text_colored(
    pm: &mut Pixmap,
    lettering: &Lettering,
    block: &TextBlock,
    x: f32,
    y: f32,
    centered: bool,
    ts: Transform,
    color: Color,
    outline: Option<f32>,
) {
    let font = lettering.font(block.kind);
    let upem = font.units_per_em().unwrap_or(1000.0);
    let scale = block.size_mm / upem;
    // Ligne de base : centre la hauteur des capitales dans l'interligne.
    let cap = font
        .outline(font.glyph_id('H'))
        .map_or(upem * 0.7, |o| o.bounds.max.y)
        * scale;
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(color);
    let bold = Lettering::embolden(block.kind) * block.size_mm;
    let stroke = Stroke {
        width: bold,
        line_join: tiny_skia::LineJoin::Round,
        ..Stroke::default()
    };
    for (i, line) in block.lines.iter().enumerate() {
        let lw = lettering.line_width(block.kind, line, block.size_mm);
        let mut pen = if centered { x - lw / 2.0 } else { x };
        pen += bold / 2.0;
        let baseline =
            y + block.line_height_mm * i as f32 + f32::midpoint(block.line_height_mm, cap);
        let mut pb = PathBuilder::new();
        for g in lettering.glyphs(block.kind, line, block.size_mm) {
            if let Some(outline) = font.outline(g.id) {
                let mut last: Option<ab_glyph::Point> = None;
                let tx = |p: ab_glyph::Point| (pen + p.x * scale, baseline - p.y * scale);
                for c in &outline.curves {
                    let start = match c {
                        OutlineCurve::Line(a, _)
                        | OutlineCurve::Quad(a, _, _)
                        | OutlineCurve::Cubic(a, _, _, _) => *a,
                    };
                    if last != Some(start) {
                        if last.is_some() {
                            pb.close();
                        }
                        let (sx, sy) = tx(start);
                        pb.move_to(sx, sy);
                    }
                    match *c {
                        OutlineCurve::Line(_, b) => {
                            let (bx, by) = tx(b);
                            pb.line_to(bx, by);
                            last = Some(b);
                        }
                        OutlineCurve::Quad(_, c1, b) => {
                            let (cx, cy) = tx(c1);
                            let (bx, by) = tx(b);
                            pb.quad_to(cx, cy, bx, by);
                            last = Some(b);
                        }
                        OutlineCurve::Cubic(_, c1, c2, b) => {
                            let (ax, ay) = tx(c1);
                            let (cx, cy) = tx(c2);
                            let (bx, by) = tx(b);
                            pb.cubic_to(ax, ay, cx, cy, bx, by);
                            last = Some(b);
                        }
                    }
                }
                if last.is_some() {
                    pb.close();
                }
            }
            pen += g.advance;
        }
        if let Some(path) = pb.finish() {
            if let Some(width) = outline {
                let mut black = Paint {
                    anti_alias: true,
                    ..Paint::default()
                };
                black.set_color(ink_color());
                let s = Stroke {
                    width,
                    line_join: tiny_skia::LineJoin::Round,
                    ..Stroke::default()
                };
                pm.stroke_path(&path, &black, &s, ts, None);
            }
            pm.fill_path(&path, &paint, FillRule::Winding, ts, None);
            if bold > 0.0 {
                pm.stroke_path(&path, &paint, &stroke, ts, None);
            }
        }
    }
}

/// Couverture : bandeau de titre et première illustration du projet en pleine page.
///
/// # Panics
///
/// Dans les mêmes conditions que [`render_page`].
pub fn render_cover(
    doc: &Document,
    images: &dyn ImageSource,
    lettering: &Lettering,
    px_per_mm: f32,
) -> Pixmap {
    let f = doc.meta.format;
    let k = px_per_mm;
    let w = (f.width_mm * k).round().max(1.0) as u32;
    let h = (f.height_mm * k).round().max(1.0) as u32;
    let mut pm = Pixmap::new(w, h).expect("taille de page valide");
    pm.fill(Color::from_rgba8(16, 30, 56, 255));
    let ts = Transform::from_scale(k, k);
    let band = f.height_mm * 0.27;
    let first = doc
        .pages()
        .flat_map(|p| p.panels.iter())
        .find_map(|c| c.image.as_ref())
        .and_then(|layer| images.image(&layer.image));
    if let Some(img) = first {
        let art = bd_core::Rect::new(0.0, band, f.width_mm, f.height_mm - band);
        draw_cover(&mut pm, &img, &art, bd_core::Point::default(), 1.0, k);
    }
    // Titre en lettres de cri, sur deux lignes au plus.
    let title = lettering.fit(
        BalloonKind::Shout,
        &doc.meta.title,
        f.width_mm * 0.13,
        f.width_mm * 0.84,
        band * 0.62,
    );
    let ty = band * 0.12 + (band * 0.62 - title.height_mm) / 2.0;
    draw_text_colored(
        &mut pm,
        lettering,
        &title,
        f.width_mm / 2.0,
        ty,
        true,
        ts,
        Color::from_rgba8(255, 210, 92, 255),
        Some(title.size_mm * 0.08),
    );
    let sub = lettering.layout(
        BalloonKind::Caption,
        "Une bande dessinée faite avec BD Maker",
        4.2,
        f.width_mm,
    );
    draw_text_colored(
        &mut pm,
        lettering,
        &sub,
        f.width_mm / 2.0,
        band * 0.78,
        true,
        ts,
        Color::WHITE,
        None,
    );
    pm
}
