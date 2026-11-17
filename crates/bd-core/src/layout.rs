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
}

impl LayoutTemplate {
    pub const ALL: [LayoutTemplate; 8] = [
        LayoutTemplate::Splash,
        LayoutTemplate::Grid4,
        LayoutTemplate::Grid6,
        LayoutTemplate::Grid9,
        LayoutTemplate::Waffle12,
        LayoutTemplate::Bands3,
        LayoutTemplate::Strip3,
        LayoutTemplate::Strip4,
    ];

    /// (bandes, cases par bande)
    pub fn grid(self) -> (usize, usize) {
        match self {
            LayoutTemplate::Splash => (1, 1),
            LayoutTemplate::Grid4 => (2, 2),
            LayoutTemplate::Grid6 => (3, 2),
            LayoutTemplate::Grid9 => (3, 3),
            LayoutTemplate::Waffle12 => (4, 3),
            LayoutTemplate::Bands3 => (3, 1),
            LayoutTemplate::Strip3 => (1, 3),
            LayoutTemplate::Strip4 => (1, 4),
        }
    }

    pub fn panel_count(self) -> usize {
        let (r, c) = self.grid();
        r * c
    }

    /// Cadres des cases, dans l'ordre de lecture (gauche à droite, haut en bas).
    pub fn frames(self, format: &PageFormat) -> Vec<Rect> {
        let (rows, cols) = self.grid();
        grid_frames(format, rows, cols)
    }
}

/// Découpe la zone utile de la page en `rows` × `cols` cases séparées par la gouttière.
pub fn grid_frames(format: &PageFormat, rows: usize, cols: usize) -> Vec<Rect> {
    let rows = rows.max(1);
    let cols = cols.max(1);
    let area = format.content_rect();
    let g = format.gutter_mm;
    let w = (area.width - g * (cols as f32 - 1.0)) / cols as f32;
    let h = (area.height - g * (rows as f32 - 1.0)) / rows as f32;
    let mut out = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        for c in 0..cols {
            out.push(Rect::new(
                area.x + c as f32 * (w + g),
                area.y + r as f32 * (h + g),
                w,
                h,
            ));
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
