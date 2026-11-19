//! Planche de démonstration de tous les types de bulles.
//!
//! `cargo run --release -p bd-render --example nuancier_bulles -- <dossier d'images> <sortie.png>`
//!
//! Le dossier d'images est facultatif (« - » pour des cases blanches).

use bd_core::{
    Balloon, BalloonId, BalloonKind, Document, ImageHash, ImageLayer, Panel, Point, ProjectKind,
    Rect,
};
use bd_render::{Lettering, RenderOptions, fit_balloon, render_page};
use std::collections::HashMap;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args.first().cloned().unwrap_or_else(|| "-".into());
    let out = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "nuancier-bulles.png".into());

    // Images de fond, chargées une fois.
    let mut images: HashMap<String, Arc<image::RgbaImage>> = HashMap::new();
    let mut names: Vec<String> = Vec::new();
    if dir != "-" {
        let mut paths: Vec<_> = std::fs::read_dir(&dir)
            .expect("dossier d'images lisible")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_file())
            .collect();
        paths.sort();
        for p in paths {
            if let Ok(img) = image::open(&p) {
                let key = format!("{:064x}", names.len() + 1);
                images.insert(key.clone(), Arc::new(img.to_rgba8()));
                names.push(key);
            }
        }
    }

    let samples: [(BalloonKind, Option<[u8; 3]>, &str, &str); 12] = [
        (BalloonKind::Speech, None, "Parole", "Bonjour, Barnabé !"),
        (BalloonKind::Shout, None, "Cri", "Au secours !"),
        (
            BalloonKind::Thought,
            None,
            "Pensée",
            "Il me cache quelque chose…",
        ),
        (BalloonKind::Whisper, None, "Murmure", "Pas un bruit…"),
        (BalloonKind::Boxed, None, "Carrée", "On part à l'aube."),
        (
            BalloonKind::Radio,
            None,
            "Radio, téléphone",
            "Ici le phare, vous m'entendez ?",
        ),
        (BalloonKind::Shaky, None, "Tremblante", "J'ai… j'ai froid…"),
        (BalloonKind::Icy, None, "Glaciale", "Sortez d'ici."),
        (BalloonKind::Monster, None, "Monstre", "Grrraaah !"),
        (
            BalloonKind::Speech,
            Some([255, 214, 222]),
            "Parole en couleur",
            "Coucou, c'est moi !",
        ),
        (
            BalloonKind::Caption,
            None,
            "Récitatif",
            "Pendant ce temps, au village…",
        ),
        (
            BalloonKind::Sfx,
            Some([236, 64, 52]),
            "Onomatopée",
            "BLAM !",
        ),
    ];

    let mut doc = Document::new("Nuancier des bulles", ProjectKind::ShortStory);
    let fmt = doc.meta.format;
    let (cols, rows) = (3usize, 4usize);
    let (margin, gutter) = (10.0_f32, 4.0_f32);
    let cw = (fmt.width_mm - 2.0 * margin - gutter * (cols as f32 - 1.0)) / cols as f32;
    let ch = (fmt.height_mm - 2.0 * margin - 6.0 - gutter * (rows as f32 - 1.0)) / rows as f32;
    let lettering = Lettering::new();
    let mut panels = Vec::new();
    for (i, &(kind, color, name, text)) in samples.iter().enumerate() {
        let (c, r) = (i % cols, i / cols);
        let f = Rect::new(
            margin + c as f32 * (cw + gutter),
            margin + r as f32 * (ch + gutter),
            cw,
            ch,
        );
        let mut panel = Panel::new(f);
        if !names.is_empty() {
            panel.image = Some(ImageLayer {
                image: ImageHash(names[i % names.len()].clone()),
                offset: Point::default(),
                scale: 1.0,
            });
        }
        let (w, h) = if kind == BalloonKind::Sfx {
            let em = 12.0;
            let w = lettering.line_width(kind, &bd_render::prepare(text), em);
            (w + 2.0, em + 2.0)
        } else {
            fit_balloon(&lettering, kind, text, cw * 0.6)
        };
        let (w, h) = (w.min(cw - 4.0), h.min(ch - 4.0));
        let frame = match kind {
            BalloonKind::Caption => Rect::new(f.x, f.y, w, h),
            BalloonKind::Sfx => Rect::new(f.center().x - w / 2.0, f.center().y - h / 2.0, w, h),
            _ => Rect::new(f.center().x - w / 2.0 + 4.0, f.y + 9.0, w, h),
        };
        let tail = kind.has_tail().then(|| {
            Point::new(
                f.x + cw * 0.36,
                (frame.bottom() + 18.0).min(f.bottom() - 3.0),
            )
        });
        panel.balloons.push(Balloon {
            id: BalloonId::new(),
            kind,
            frame,
            tail,
            text: text.into(),
            speaker: None,
            angle: if kind == BalloonKind::Sfx { -10.0 } else { 0.0 },
            color,
        });
        // Étiquette du type, en récitatif dans le coin (sauf pour le récitatif lui-même).
        if kind != BalloonKind::Caption {
            let (lw, lh) = fit_balloon(&lettering, BalloonKind::Caption, name, cw);
            panel.balloons.push(Balloon {
                id: BalloonId::new(),
                kind: BalloonKind::Caption,
                frame: Rect::new(f.x, f.y, lw, lh),
                tail: None,
                text: name.into(),
                speaker: None,
                angle: 0.0,
                color: Some([255, 255, 255]),
            });
        }
        panels.push(panel);
    }
    let page = &mut doc.chapters[0].pages[0];
    page.panels = panels;
    let page = doc.pages().next().expect("une planche");
    let source = |h: &ImageHash| images.get(&h.0).cloned();
    let pm = render_page(
        &doc,
        page,
        &source,
        &lettering,
        RenderOptions {
            px_per_mm: 6.0,
            page_number: None,
            lettering: true,
        },
    );
    pm.save_png(&out).expect("PNG écrit");
    println!("{out}");
}
