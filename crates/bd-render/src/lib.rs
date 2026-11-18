//! # bd-render
//!
//! Le rendu des planches, partagé par l'aperçu de l'application et les exports :
//! ce qu'on voit à l'écran est exactement ce qui sera imprimé.
//!
//! - [`Lettering`] : polices de lettrage BD embarquées et mise en lignes du texte ;
//! - [`render_page`] : dessine une planche (illustrations, cases, bulles, texte) ;
//! - [`fit_balloon`] : dimensionne une bulle d'après son texte ;
//! - [`write_pdf`] : assemble les planches rendues en PDF.

mod lettering;
mod page;
mod pdf;

pub use lettering::{Lettering, TextBlock, default_size_mm, prepare};
pub use page::{ImageSource, RenderOptions, render_cover, render_page};
pub use pdf::{PdfPage, write_pdf};
pub use tiny_skia::Pixmap;

use bd_core::{BalloonKind, balloon_size_for_text};

/// Taille (largeur, hauteur) en mm d'une bulle qui contient `text`, sans dépasser
/// `max_text_width` mm de texte par ligne.
pub fn fit_balloon(
    lettering: &Lettering,
    kind: BalloonKind,
    text: &str,
    max_text_width: f32,
) -> (f32, f32) {
    let block = lettering.balanced(kind, text, default_size_mm(kind), max_text_width);
    balloon_size_for_text(kind, block.width_mm, block.height_mm)
}

/// Résolution d'impression : 300 dpi.
pub const PRINT_PX_PER_MM: f32 = 300.0 / 25.4;

/// Exporte l'album en PDF à 300 dpi : couverture (si demandée) puis les planches.
pub fn export_pdf(doc: &bd_core::Document, images: &dyn ImageSource, cover: bool) -> Vec<u8> {
    let lettering = Lettering::new();
    let f = doc.meta.format;
    let mut pixmaps = Vec::new();
    if cover {
        pixmaps.push(render_cover(doc, images, &lettering, PRINT_PX_PER_MM));
    }
    for (i, page) in doc.pages().enumerate() {
        pixmaps.push(render_page(
            doc,
            page,
            images,
            &lettering,
            RenderOptions {
                px_per_mm: PRINT_PX_PER_MM,
                page_number: Some(i + 1),
                lettering: true,
            },
        ));
    }
    let pages: Vec<PdfPage<'_>> = pixmaps
        .iter()
        .map(|pixmap| PdfPage {
            pixmap,
            width_mm: f.width_mm,
            height_mm: f.height_mm,
        })
        .collect();
    write_pdf(&pages, &doc.meta.title)
}
