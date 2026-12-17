//! Tests d'intégration du rendu des planches.

use bd_core::{Balloon, BalloonId, BalloonKind, Document, ImageHash, Point, ProjectKind, Rect};
use bd_render::{Lettering, RenderOptions, export_pdf, fit_balloon, render_page};
use std::sync::Arc;

fn no_images(_: &ImageHash) -> Option<Arc<image::RgbaImage>> {
    None
}

#[test]
fn balloons_grow_with_their_text() {
    let l = Lettering::new();
    let (w1, h1) = fit_balloon(&l, BalloonKind::Speech, "Oui !", 50.0);
    let (w2, h2) = fit_balloon(
        &l,
        BalloonKind::Speech,
        "Une phrase bien plus longue qui tient sur plusieurs lignes, forcément.",
        50.0,
    );
    assert!(w2 > w1 && h2 > h1);
    // Pas de coupure de ligne juste avant un point d'exclamation.
    let block = l.layout(
        BalloonKind::Speech,
        "Regarde le bateau de Monsieur Morvan !",
        3.7,
        30.0,
    );
    assert!(block.lines.iter().all(|line| !line.starts_with('!')));
}

#[test]
fn renders_a_page_and_a_pdf() {
    let mut doc = Document::new("Essai", ProjectKind::ShortStory);
    let panel = &mut doc.chapters[0].pages[0].panels[0];
    let f = panel.frame;
    for (i, kind) in [
        BalloonKind::Speech,
        BalloonKind::Shout,
        BalloonKind::Thought,
        BalloonKind::Caption,
        BalloonKind::Sfx,
    ]
    .into_iter()
    .enumerate()
    {
        panel.balloons.push(Balloon {
            id: BalloonId::new(),
            kind,
            frame: Rect::new(f.x + 2.0, f.y + 2.0 + i as f32 * 12.0, 40.0, 10.0),
            tail: Some(Point::new(f.x + 60.0, f.bottom() - 2.0)),
            text: "Bonjour, ça va ?".into(),
            speaker: None,
            angle: -8.0,
            color: None,
        });
    }
    let page = doc.pages().next().unwrap();
    let pm = render_page(
        &doc,
        page,
        &no_images,
        &Lettering::new(),
        RenderOptions {
            px_per_mm: 2.0,
            page_number: Some(1),
            lettering: true,
        },
    );
    assert_eq!(pm.width(), 420);
    // Le papier est blanc, le lettrage a laissé de l'encre.
    assert!(pm.pixels().iter().any(|p| p.red() < 60));
    let pdf = export_pdf(&doc, &no_images, true);
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(pdf.ends_with(b"%%EOF\n"));
}
