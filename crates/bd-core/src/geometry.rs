//! Géométrie de la planche, en millimètres depuis le coin haut gauche de la page.

use serde::{Deserialize, Serialize};

/// Un point, en millimètres.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Point {
    /// Abscisse, en mm.
    pub x: f32,
    /// Ordonnée, en mm, vers le bas.
    pub y: f32,
}

impl Point {
    /// Crée un point.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Vrai si les deux coordonnées sont finies (ni NaN ni infinies).
    pub fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Un rectangle aligné sur les axes, en millimètres.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    /// Bord gauche, en mm.
    pub x: f32,
    /// Bord haut, en mm.
    pub y: f32,
    /// Largeur, en mm.
    pub width: f32,
    /// Hauteur, en mm.
    pub height: f32,
}

impl Rect {
    /// Crée un rectangle depuis son coin haut gauche et sa taille.
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Bord droit (`x + width`).
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    /// Bord bas (`y + height`).
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    /// Centre du rectangle.
    pub fn center(&self) -> Point {
        Point::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// Vrai si toutes les valeurs sont finies et la taille strictement positive.
    pub fn is_valid(&self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|v| v.is_finite())
            && self.width > 0.0
            && self.height > 0.0
    }

    /// Vrai si le point est dans le rectangle, bords compris.
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }

    /// Vrai si `other` est entièrement contenu dans ce rectangle (avec une tolérance de 0,01 mm).
    pub fn contains_rect(&self, other: &Rect) -> bool {
        const EPS: f32 = 0.01;
        other.x >= self.x - EPS
            && other.y >= self.y - EPS
            && other.right() <= self.right() + EPS
            && other.bottom() <= self.bottom() + EPS
    }

    /// Coupe le rectangle en deux, horizontalement (`vertical == false`, une case au-dessus
    /// de l'autre) ou verticalement (côte à côte), en laissant `gutter` mm entre les deux.
    /// `ratio` est la part du premier morceau (entre 0,1 et 0,9).
    pub fn split(&self, vertical: bool, ratio: f32, gutter: f32) -> Option<(Rect, Rect)> {
        let ratio = ratio.clamp(0.1, 0.9);
        if vertical {
            let usable = self.width - gutter;
            if usable <= 0.0 {
                return None;
            }
            let w1 = usable * ratio;
            Some((
                Rect::new(self.x, self.y, w1, self.height),
                Rect::new(self.x + w1 + gutter, self.y, usable - w1, self.height),
            ))
        } else {
            let usable = self.height - gutter;
            if usable <= 0.0 {
                return None;
            }
            let h1 = usable * ratio;
            Some((
                Rect::new(self.x, self.y, self.width, h1),
                Rect::new(self.x, self.y + h1 + gutter, self.width, usable - h1),
            ))
        }
    }
}

/// Format de page d'un projet.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PageFormat {
    /// Largeur de la page, en mm.
    pub width_mm: f32,
    /// Hauteur de la page, en mm.
    pub height_mm: f32,
    /// Marge intérieure (zone de sécurité) en mm.
    pub margin_mm: f32,
    /// Espace entre les cases (gouttière) en mm.
    pub gutter_mm: f32,
}

impl PageFormat {
    /// Album franco-belge classique (proche du 24 × 32 cm).
    pub const ALBUM: PageFormat = PageFormat {
        width_mm: 240.0,
        height_mm: 320.0,
        margin_mm: 12.0,
        gutter_mm: 4.0,
    };
    /// A4 portrait, pratique pour l'impression maison.
    pub const A4: PageFormat = PageFormat {
        width_mm: 210.0,
        height_mm: 297.0,
        margin_mm: 10.0,
        gutter_mm: 4.0,
    };
    /// Bande horizontale (strip) au format paysage.
    pub const STRIP: PageFormat = PageFormat {
        width_mm: 297.0,
        height_mm: 105.0,
        margin_mm: 6.0,
        gutter_mm: 4.0,
    };

    /// La page entière, marges comprises.
    pub fn page_rect(&self) -> Rect {
        Rect::new(0.0, 0.0, self.width_mm, self.height_mm)
    }

    /// Zone utile à l'intérieur des marges.
    pub fn content_rect(&self) -> Rect {
        Rect::new(
            self.margin_mm,
            self.margin_mm,
            self.width_mm - 2.0 * self.margin_mm,
            self.height_mm - 2.0 * self.margin_mm,
        )
    }
}
