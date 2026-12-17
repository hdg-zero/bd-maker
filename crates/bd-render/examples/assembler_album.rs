//! Assemble un projet `.bdm` à partir d'un scénario JSON et d'un dossier d'images.
//!
//! ```sh
//! # 1. Plan des cases (taille et proportions de chaque illustration à générer)
//! cargo run --release -p bd-render --example assembler_album -- plan scenario.json plan.json
//! # 2. Projet complet
//! cargo run --release -p bd-render --example assembler_album -- album scenario.json images/ album.bdm
//! ```
//!
//! Chaque planche choisit son gabarit (`layout`, ex. `Opening`, `Zigzag`). Les images
//! s'appellent `p<planche>c<case>.png|jpg|webp`. Les bulles sont dimensionnées d'après
//! leur texte ; le scénario ne donne que leur position (`at`, centre de la bulle en
//! fractions de la case), la bouche du personnage (`tail`) et, pour un récitatif, le
//! coin de la case où le caler (`corner`).

use bd_core::{
    Balloon, BalloonId, BalloonKind, Character, Document, ImageLayer, LayoutTemplate, Page, Point,
    ProjectKind, Rect,
};
use bd_render::{Lettering, fit_balloon};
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
    description: String,
    #[serde(default)]
    fiche: Option<String>,
}

#[derive(Deserialize)]
struct PageSpec {
    #[serde(default)]
    layout: Option<LayoutTemplate>,
    script: String,
    panels: Vec<PanelSpec>,
}

#[derive(Deserialize)]
struct PanelSpec {
    /// Cadre libre [x, y, largeur, hauteur] en fractions de la zone utile (gouttières
    /// comprises) ; remplace le gabarit de la planche.
    #[serde(default)]
    frame: Option<[f32; 4]>,
    /// Point d'intérêt de l'illustration [fx, fy] gardé visible au recadrage.
    #[serde(default)]
    focus: Option<[f32; 2]>,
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
    /// Centre souhaité de la bulle, en fractions de la case.
    #[serde(default)]
    at: Option<[f32; 2]>,
    /// Coin de la case pour un récitatif : "tl", "tr", "bl", "br".
    #[serde(default)]
    corner: Option<String>,
    /// Autre écriture de `at` / `corner` : [x, y] ou "hg", "hd", "bg", "bd".
    #[serde(default)]
    pos: Option<serde_json::Value>,
    /// Onomatopée : corps (mm, ou px d'une planche de 1950 px si > 30), angle, couleur.
    #[serde(default)]
    size: Option<f32>,
    #[serde(default)]
    angle: Option<f32>,
    #[serde(default)]
    color: Option<[u8; 3]>,
    /// Bouche du personnage, en fractions de la case.
    #[serde(default)]
    tail: Option<[f32; 2]>,
    #[serde(default)]
    speaker: Option<String>,
    /// Largeur maximale d'une ligne de texte, en mm.
    #[serde(default)]
    max_width: Option<f32>,
}

fn find_image(dir: &Path, page: usize, panel: usize) -> Option<PathBuf> {
    ["png", "jpg", "webp"]
        .iter()
        .map(|ext| dir.join(format!("p{page}c{panel}.{ext}")))
        .find(|p| p.is_file())
}

fn layout_for(spec: &PageSpec) -> LayoutTemplate {
    spec.layout.unwrap_or(match spec.panels.len() {
        1 => LayoutTemplate::Splash,
        3 => LayoutTemplate::Bands3,
        4 => LayoutTemplate::Grid4,
        5 => LayoutTemplate::Finale,
        9 => LayoutTemplate::Grid9,
        12 => LayoutTemplate::Waffle12,
        _ => LayoutTemplate::Opening,
    })
}

/// Proportions proposées par les générateurs d'images, la plus proche de la case.
fn nearest_aspect(w: f32, h: f32) -> &'static str {
    // Recraft refuse le 21:9 : une case plus large est recadrée depuis le 16:9.
    const RATIOS: [(&str, f32); 8] = [
        ("16:9", 16.0 / 9.0),
        ("3:2", 1.5),
        ("4:3", 4.0 / 3.0),
        ("1:1", 1.0),
        ("3:4", 0.75),
        ("2:3", 2.0 / 3.0),
        ("9:16", 9.0 / 16.0),
        ("4:5", 0.8),
    ];
    let r = (w / h).ln();
    RATIOS
        .iter()
        .min_by(|a, b| (a.1.ln() - r).abs().total_cmp(&(b.1.ln() - r).abs()))
        .map(|(n, _)| *n)
        .unwrap_or("1:1")
}

/// Place les bulles d'une case : taille d'après le texte, position voulue, puis
/// recalage dans la case et décalage vers le bas si deux bulles se chevauchent.
fn place_balloons(
    lettering: &Lettering,
    f: &Rect,
    specs: &[BalloonSpec],
    cast: &HashMap<String, bd_core::CharacterId>,
) -> Vec<Balloon> {
    let margin = 1.6;
    let mut placed: Vec<Balloon> = Vec::new();
    for s in specs {
        let (at, corner) = match &s.pos {
            Some(serde_json::Value::Array(v)) if v.len() == 2 => (
                Some([
                    v[0].as_f64().unwrap_or(0.5) as f32,
                    v[1].as_f64().unwrap_or(0.2) as f32,
                ]),
                None,
            ),
            Some(serde_json::Value::String(c)) => (
                None,
                Some(
                    match c.as_str() {
                        "hg" => "tl",
                        "hd" => "tr",
                        "bg" => "bl",
                        "bd" => "br",
                        other => other,
                    }
                    .to_owned(),
                ),
            ),
            _ => (s.at, s.corner.clone()),
        };
        let max_text = s.max_width.unwrap_or((f.width * 0.58).clamp(22.0, 52.0));
        let (mut w, mut h) = if s.kind == BalloonKind::Sfx {
            let em = s
                .size
                .map(|v| if v > 30.0 { v * 210.0 / 1950.0 } else { v })
                .unwrap_or(9.0);
            let line = lettering.line_width(BalloonKind::Sfx, &bd_render::prepare(&s.text), em);
            (line + 2.0, em + 2.0)
        } else {
            fit_balloon(lettering, s.kind, &s.text, max_text)
        };
        w = w.min(f.width - 2.0 * margin);
        h = h.min(f.height - 2.0 * margin);
        let (x, y) = match (s.kind, corner.as_deref()) {
            (BalloonKind::Caption, Some(c)) => {
                // Récitatif calé dans le coin, contre le cadre de la case.
                let x = if c.ends_with('r') { f.right() - w } else { f.x };
                let y = if c.starts_with('b') {
                    f.bottom() - h
                } else {
                    f.y
                };
                (x, y)
            }
            _ => {
                let [ax, ay] = at.unwrap_or([0.5, 0.15]);
                let cx = f.x + ax * f.width;
                let cy = f.y + ay * f.height;
                let min_x = f.x + margin;
                let max_x = (f.right() - margin - w).max(min_x);
                let min_y = f.y + margin;
                let max_y = (f.bottom() - margin - h).max(min_y);
                (
                    (cx - w / 2.0).clamp(min_x, max_x),
                    (cy - h / 2.0).clamp(min_y, max_y),
                )
            }
        };
        let mut frame = Rect::new(x, y, w, h);
        // Pas de chevauchement avec les bulles déjà posées : on descend.
        for other in placed.iter().filter(|_| s.kind != BalloonKind::Sfx) {
            let o = other.frame;
            let overlap = frame.x < o.right()
                && o.x < frame.right()
                && frame.y < o.bottom()
                && o.y < frame.bottom();
            if overlap {
                frame.y = (o.bottom() + 1.0).min(f.bottom() - margin - h);
            }
        }
        placed.push(Balloon {
            id: BalloonId::new(),
            kind: s.kind,
            frame,
            tail: s
                .tail
                .map(|[tx, ty]| Point::new(f.x + tx * f.width, f.y + ty * f.height)),
            text: s.text.clone(),
            speaker: s.speaker.as_ref().and_then(|k| cast.get(k).copied()),
            angle: s.angle.unwrap_or(0.0),
            color: s.color,
        });
    }
    placed
}

/// Décalage (mm) qui garde le point d'intérêt `focus` de l'image au centre de la case,
/// autant que le recadrage le permet.
fn focus_offset(
    bytes: &[u8],
    f: &Rect,
    [fx, fy]: [f32; 2],
) -> Result<Point, Box<dyn std::error::Error>> {
    let (iw, ih) = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()?
        .into_dimensions()?;
    let s = (f.width / iw as f32).max(f.height / ih as f32);
    let (dw, dh) = (iw as f32 * s, ih as f32 * s);
    let ox = ((0.5 - fx) * dw).clamp(-(dw - f.width) / 2.0, (dw - f.width) / 2.0);
    let oy = ((0.5 - fy) * dh).clamp(-(dh - f.height) / 2.0, (dh - f.height) / 2.0);
    Ok(Point::new(ox, oy))
}

type Pending = Vec<(usize, usize, Vec<u8>, Point)>;

fn build(
    scn: &Scenario,
    images: Option<&Path>,
) -> Result<(Document, Pending), Box<dyn std::error::Error>> {
    let lettering = Lettering::new();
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
    let mut pending = Vec::new();
    let mut pages = Vec::new();
    for (pi, ps) in scn.pages.iter().enumerate() {
        let layout = layout_for(ps);
        let mut page = Page::with_layout(&format, layout);
        if ps.panels.iter().all(|p| p.frame.is_some()) {
            // Découpage libre : cadres relatifs à la zone utile, gouttière retirée
            // sur les bords intérieurs.
            let area = format.content_rect();
            let g = format.gutter_mm / 2.0;
            page.panels = ps
                .panels
                .iter()
                .map(|p| {
                    let [fx, fy, fw, fh] = p.frame.unwrap_or([0.0, 0.0, 1.0, 1.0]);
                    let inner = |v: f32| if v > 0.001 && v < 0.999 { g } else { 0.0 };
                    let x0 = area.x + fx * area.width + inner(fx);
                    let y0 = area.y + fy * area.height + inner(fy);
                    let x1 = area.x + (fx + fw) * area.width - inner(fx + fw);
                    let y1 = area.y + (fy + fh) * area.height - inner(fy + fh);
                    bd_core::Panel::new(Rect::new(x0, y0, x1 - x0, y1 - y0))
                })
                .collect();
        }
        if page.panels.len() != ps.panels.len() {
            return Err(format!(
                "planche {} : le gabarit {layout:?} a {} cases, le scénario en décrit {}",
                pi + 1,
                page.panels.len(),
                ps.panels.len()
            )
            .into());
        }
        page.script = ps.script.clone();
        for (ci, (panel, spec)) in page.panels.iter_mut().zip(&ps.panels).enumerate() {
            panel.script = spec.script.clone();
            panel.characters = spec
                .characters
                .iter()
                .filter_map(|k| cast.get(k).copied())
                .collect();
            panel.balloons = place_balloons(&lettering, &panel.frame, &spec.balloons, &cast);
            if let Some(path) = images.and_then(|d| find_image(d, pi + 1, ci + 1)) {
                let bytes = std::fs::read(path)?;
                let offset = match spec.focus {
                    Some(focus) => focus_offset(&bytes, &panel.frame, focus)?,
                    None => Point::default(),
                };
                pending.push((pi, ci, bytes, offset));
            }
        }
        pages.push(page);
    }
    doc.chapters[0].pages = pages;
    Ok((doc, pending))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["plan", scenario, out] => {
            let scn: Scenario = serde_json::from_str(&std::fs::read_to_string(scenario)?)?;
            let (doc, _) = build(&scn, None)?;
            let mut plan = serde_json::Map::new();
            for (pi, page) in doc.pages().enumerate() {
                for (ci, panel) in page.panels.iter().enumerate() {
                    let f = panel.frame;
                    plan.insert(
                        format!("p{}c{}", pi + 1, ci + 1),
                        serde_json::json!({
                            "width_mm": f.width,
                            "height_mm": f.height,
                            "aspect": nearest_aspect(f.width, f.height),
                        }),
                    );
                }
            }
            std::fs::write(out, serde_json::to_vec_pretty(&plan)?)?;
            println!("{out} : {} cases", plan.len());
        }
        ["album", scenario, images, out] => {
            let scn: Scenario = serde_json::from_str(&std::fs::read_to_string(scenario)?)?;
            let (mut doc, pending) = build(&scn, Some(Path::new(images)))?;
            let mut file = ProjectFile::create(out, &doc)?;
            let count = pending.len();
            for (pi, ci, bytes, offset) in pending {
                let hash = file.put_image(&bytes)?;
                doc.chapters[0].pages[pi].panels[ci].image = Some(ImageLayer {
                    image: hash,
                    offset,
                    scale: 1.0,
                });
            }
            file.checkpoint(&doc)?;
            file.save_version(&doc, "Album assemblé")?;
            file.close(&doc)?;
            println!("{out} : {} planches, {count} images", doc.page_count());
        }
        _ => {
            eprintln!("usage : assembler_album plan <scenario.json> <plan.json>");
            eprintln!(
                "        assembler_album album <scenario.json> <dossier_images> <sortie.bdm>"
            );
            std::process::exit(2);
        }
    }
    Ok(())
}
