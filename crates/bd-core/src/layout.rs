//! Gabarits de planche : grilles de cases calculées à partir du format de page.

use crate::geometry::{PageFormat, Rect};
use serde::{Deserialize, Serialize};

/// Gabarits proposés sur vignettes à l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LayoutTemplate {
    /// Une seule grande case (planche « splash »).
    Splash,
    /// 2 × 2 cases.
    Grid4,
    /// 3 bandes de 2 cases.
    Grid6,
    /// 3 × 3 cases.
    Grid9,
    /// Gaufrier franco-belge : 4 bandes de 3 cases.
    Waffle12,
    /// 3 bandes pleine largeur.
    Bands3,
    /// Strip de 3 cases.
    Strip3,
    /// Strip de 4 cases.
    Strip4,
    /// Ouverture : une grande case panoramique, puis 2 cases, puis 3.
    Opening,
    /// Zigzag : trois bandes de deux cases inégales qui alternent, la dernière plus haute.
    Zigzag,
    /// Colonne : une case haute à gauche, deux cases empilées à droite, une bande en bas.
    TallLeft,
    /// Final : deux bandes de petites cases, puis une grande case de conclusion.
    Finale,
    /// Rythme : une bande de 3 cases étroites encadrée par deux bandes panoramiques.
    Rhythm,
    /// Gros plan : une grande case centrale entre deux bandes de 2 cases.
    Spotlight,
}

/// Une colonne d'une bande : sa largeur relative et, si elle est découpée en cases
/// empilées, la hauteur relative de chacune.
type Cell = (f32, Vec<f32>);
/// Une bande : sa hauteur relative et ses colonnes.
type Band = (f32, Vec<Cell>);

impl LayoutTemplate {
    /// Tous les gabarits, dans l'ordre où l'interface les propose.
    pub const ALL: [LayoutTemplate; 14] = [
        LayoutTemplate::Splash,
        LayoutTemplate::Grid4,
        LayoutTemplate::Grid6,
        LayoutTemplate::Grid9,
        LayoutTemplate::Waffle12,
        LayoutTemplate::Bands3,
        LayoutTemplate::Strip3,
        LayoutTemplate::Strip4,
        LayoutTemplate::Opening,
        LayoutTemplate::Zigzag,
        LayoutTemplate::TallLeft,
        LayoutTemplate::Finale,
        LayoutTemplate::Rhythm,
        LayoutTemplate::Spotlight,
    ];

    /// Description de la planche : bandes de haut en bas, colonnes de gauche à droite.
    fn bands(self) -> Vec<Band> {
        match self {
            LayoutTemplate::Splash => vec![(1.0, vec![(1.0, vec![1.0])])],
            LayoutTemplate::Grid4 => vec![(1.0, vec![(1.0, vec![1.0]), (1.0, vec![1.0])]); 2],
            LayoutTemplate::Grid6 => vec![(1.0, vec![(1.0, vec![1.0]), (1.0, vec![1.0])]); 3],
            LayoutTemplate::Grid9 => vec![
                (
                    1.0,
                    vec![(1.0, vec![1.0]), (1.0, vec![1.0]), (1.0, vec![1.0])]
                );
                3
            ],
            LayoutTemplate::Waffle12 => vec![
                (
                    1.0,
                    vec![(1.0, vec![1.0]), (1.0, vec![1.0]), (1.0, vec![1.0])]
                );
                4
            ],
            LayoutTemplate::Bands3 => vec![(1.0, vec![(1.0, vec![1.0])]); 3],
            LayoutTemplate::Strip3 => vec![(
                1.0,
                vec![(1.0, vec![1.0]), (1.0, vec![1.0]), (1.0, vec![1.0])],
            )],
            LayoutTemplate::Strip4 => vec![(
                1.0,
                vec![
                    (1.0, vec![1.0]),
                    (1.0, vec![1.0]),
                    (1.0, vec![1.0]),
                    (1.0, vec![1.0]),
                ],
            )],
            LayoutTemplate::Opening => vec![
                (1.25, vec![(1.0, vec![1.0])]),
                (1.0, vec![(1.3, vec![1.0]), (1.0, vec![1.0])]),
                (
                    1.0,
                    vec![(1.0, vec![1.0]), (1.0, vec![1.0]), (1.0, vec![1.0])],
                ),
            ],
            LayoutTemplate::Zigzag => vec![
                (1.0, vec![(1.0, vec![1.0]), (1.6, vec![1.0])]),
                (1.0, vec![(1.6, vec![1.0]), (1.0, vec![1.0])]),
                (1.3, vec![(1.0, vec![1.0]), (1.7, vec![1.0])]),
            ],
            LayoutTemplate::TallLeft => vec![
                (2.0, vec![(1.0, vec![1.0]), (1.15, vec![1.0, 1.0])]),
                (1.0, vec![(1.0, vec![1.0]), (1.4, vec![1.0])]),
            ],
            LayoutTemplate::Finale => vec![
                (
                    0.85,
                    vec![(1.0, vec![1.0]), (1.0, vec![1.0]), (1.0, vec![1.0])],
                ),
                (0.85, vec![(1.4, vec![1.0]), (1.0, vec![1.0])]),
                (1.6, vec![(1.0, vec![1.0])]),
            ],
            LayoutTemplate::Rhythm => vec![
                (1.0, vec![(1.0, vec![1.0])]),
                (
                    1.1,
                    vec![(1.0, vec![1.0]), (1.0, vec![1.0]), (1.0, vec![1.0])],
                ),
                (1.0, vec![(1.0, vec![1.0])]),
            ],
            LayoutTemplate::Spotlight => vec![
                (0.8, vec![(1.0, vec![1.0]), (1.3, vec![1.0])]),
                (1.6, vec![(1.0, vec![1.0])]),
                (0.8, vec![(1.3, vec![1.0]), (1.0, vec![1.0])]),
            ],
        }
    }

    /// Nombre de cases produites par le gabarit.
    pub fn panel_count(self) -> usize {
        self.bands()
            .iter()
            .flat_map(|(_, cells)| cells.iter())
            .map(|(_, stack)| stack.len())
            .sum()
    }

    /// Cadres des cases, dans l'ordre de lecture (bande par bande, de gauche à droite,
    /// et de haut en bas dans une colonne empilée).
    pub fn frames(self, format: &PageFormat) -> Vec<Rect> {
        band_frames(format.content_rect(), format.gutter_mm, &self.bands())
    }
}

/// Répartit `total` (moins les gouttières) selon des poids.
fn split(
    start: f32,
    total: f32,
    gutter: f32,
    weights: impl Iterator<Item = f32> + Clone,
) -> Vec<(f32, f32)> {
    let n = weights.clone().count().max(1);
    let sum: f32 = weights.clone().sum::<f32>().max(f32::EPSILON);
    let avail = total - gutter * (n as f32 - 1.0);
    let mut pos = start;
    weights
        .map(|w| {
            let len = avail * w / sum;
            let out = (pos, len);
            pos += len + gutter;
            out
        })
        .collect()
}

fn band_frames(area: Rect, g: f32, bands: &[Band]) -> Vec<Rect> {
    let mut out = Vec::new();
    for ((y, h), (_, cells)) in split(area.y, area.height, g, bands.iter().map(|b| b.0))
        .into_iter()
        .zip(bands)
    {
        for ((x, w), (_, stack)) in split(area.x, area.width, g, cells.iter().map(|c| c.0))
            .into_iter()
            .zip(cells)
        {
            for (sy, sh) in split(y, h, g, stack.iter().copied()) {
                out.push(Rect::new(x, sy, w, sh));
            }
        }
    }
    out
}

/// Découpe la zone utile de la page en `rows` × `cols` cases séparées par la gouttière.
pub fn grid_frames(format: &PageFormat, rows: usize, cols: usize) -> Vec<Rect> {
    let area = format.content_rect();
    let g = format.gutter_mm;
    let mut out = Vec::with_capacity(rows * cols);
    for (y, h) in split(
        area.y,
        area.height,
        g,
        std::iter::repeat_n(1.0, rows.max(1)),
    ) {
        for (x, w) in split(area.x, area.width, g, std::iter::repeat_n(1.0, cols.max(1))) {
            out.push(Rect::new(x, y, w, h));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_stay_inside_content_area_and_do_not_overlap() {
        for format in [PageFormat::ALBUM, PageFormat::A4, PageFormat::STRIP] {
            for t in LayoutTemplate::ALL {
                let frames = t.frames(&format);
                assert_eq!(frames.len(), t.panel_count());
                for (i, a) in frames.iter().enumerate() {
                    assert!(a.is_valid(), "{t:?}");
                    assert!(format.content_rect().contains_rect(a), "{t:?} {a:?}");
                    for b in &frames[i + 1..] {
                        let overlap = a.x < b.right() - 0.01
                            && b.x < a.right() - 0.01
                            && a.y < b.bottom() - 0.01
                            && b.y < a.bottom() - 0.01;
                        assert!(!overlap, "{t:?}: {a:?} chevauche {b:?}");
                    }
                }
            }
        }
    }
}
