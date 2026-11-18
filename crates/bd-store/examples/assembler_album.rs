//! Assemble un projet `.bdm` à partir d'un scénario JSON et d'un dossier d'images.
//!
//! ```sh
//! cargo run --release -p bd-store --example assembler_album -- scenario.json images/ album.bdm
//! ```
//!
//! Les images s'appellent `p<planche>c<case>.png|jpg|webp` (à partir de 1). Une case sans
//! image reste vide. Les positions des bulles sont données en fractions de la case.

use bd_core::{
    Balloon, BalloonId, BalloonKind, Character, Document, ImageLayer, LayoutTemplate, Page,
    Point, ProjectKind, Rect,
};
use bd_store::ProjectFile;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Scenario {
    title: String,
    synopsis: String,
    style: String,
    characters: Vec<CharacterSpec>,
    pages: Vec<PageSpec>,
}

#[derive(Deserialize)]
struct CharacterSpec {
    key: String,
    name: String,
    /// Description en anglais, utilisée dans les prompts d'image.
    description: String,
    /// Fiche en français, affichée dans l'appli (à défaut, la description).
    #[serde(default)]
    fiche: Option<String>,
}

#[derive(Deserialize)]
struct PageSpec {
    script: String,
    panels: Vec<PanelSpec>,
}

#[derive(Deserialize)]
struct PanelSpec {
    script: String,
    #[serde(default)]
    characters: Vec<String>,
    #[serde(default)]
    balloons: Vec<BalloonSpec>,
}

#[derive(Deserialize)]
struct BalloonSpec {
    kind: BalloonKind,
    text: String,
    /// x, y, largeur, hauteur en fractions de la case.
    #[serde(rename = "box")]
    frame: [f32; 4],
    #[serde(default)]
    tail: Option<[f32; 2]>,
    #[serde(default)]
    speaker: Option<String>,
}

fn find_image(dir: &Path, page: usize, panel: usize) -> Option<PathBuf> {
    ["png", "jpg", "webp"]
        .iter()
        .map(|ext| dir.join(format!("p{page}c{panel}.{ext}")))
        .find(|p| p.is_file())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [scenario, images, out] = args.as_slice() else {
        eprintln!("usage : assembler_album <scenario.json> <dossier_images> <sortie.bdm>");
        std::process::exit(2);
    };
    let scn: Scenario = serde_json::from_str(&std::fs::read_to_string(scenario)?)?;
    let images = Path::new(images);

    let mut doc = Document::new(&scn.title, ProjectKind::ShortStory);
    doc.meta.synopsis = scn.synopsis.clone();
    doc.meta.style = scn.style.clone();
    doc.chapters[0].title = scn.title.clone();

    let mut cast = HashMap::new();
    for c in &scn.characters {
        let mut ch = Character::new(&c.name);
        ch.description = c.fiche.clone().unwrap_or_else(|| c.description.clone());
        cast.insert(c.key.clone(), ch.id);
        doc.characters.push(ch);
    }

    let format = doc.meta.format;
    let mut pending_images = Vec::new();
    let mut pages = Vec::new();
    for (pi, ps) in scn.pages.iter().enumerate() {
        let layout = match ps.panels.len() {
            1 => LayoutTemplate::Splash,
            4 => LayoutTemplate::Grid4,
            9 => LayoutTemplate::Grid9,
            12 => LayoutTemplate::Waffle12,
            3 => LayoutTemplate::Bands3,
            _ => LayoutTemplate::Grid6,
        };
        let mut page = Page::with_layout(&format, layout);
        page.script = ps.script.clone();
        for (ci, (panel, spec)) in page.panels.iter_mut().zip(&ps.panels).enumerate() {
            let f = panel.frame;
            panel.script = spec.script.clone();
            panel.characters = spec.characters.iter().filter_map(|k| cast.get(k).copied()).collect();
            for b in &spec.balloons {
                let [x, y, w, h] = b.frame;
                panel.balloons.push(Balloon {
                    id: BalloonId::new(),
                    kind: b.kind,
                    frame: Rect::new(f.x + x * f.width, f.y + y * f.height, w * f.width, h * f.height),
                    tail: b.tail.map(|[tx, ty]| Point::new(f.x + tx * f.width, f.y + ty * f.height)),
                    text: b.text.clone(),
                    speaker: b.speaker.as_ref().and_then(|k| cast.get(k).copied()),
                });
            }
            if let Some(path) = find_image(images, pi + 1, ci + 1) {
                pending_images.push((pages.len(), ci, std::fs::read(path)?));
            }
        }
        pages.push(page);
    }
    doc.chapters[0].pages = pages;

    // Les empreintes se calculent en rangeant les images ; on crée donc le fichier
    // avec un document provisoire, puis on écrit la version finale comme instantané.
    let mut file = ProjectFile::create(out, &doc)?;
    let mut count = 0;
    for (pi, ci, bytes) in pending_images {
        let hash = file.put_image(&bytes)?;
        doc.chapters[0].pages[pi].panels[ci].image = Some(ImageLayer {
            image: hash,
            offset: Point::default(),
            scale: 1.0,
        });
        count += 1;
    }
    file.checkpoint(&doc)?;
    file.save_version(&doc, "Album assemblé")?;
    // Copie lisible (projet.json + images) pour l'export PDF.
    if let Some(dir) = std::env::var_os("BD_EXPORT_DOSSIER") {
        bd_store::export_folder(&file, &doc, Path::new(&dir))?;
    }
    file.close(&doc)?;
    println!("{out} : {} planches, {count} images", doc.page_count());
    Ok(())
}
