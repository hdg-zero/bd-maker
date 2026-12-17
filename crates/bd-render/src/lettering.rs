//! Lettrage : mise en lignes du texte des bulles avec les polices de BD embarquées.
//!
//! Convention de la BD franco-belge : texte en capitales, centré dans les bulles,
//! calé à gauche dans les récitatifs. Dialogues et récitatifs en Patrick Hand (écriture
//! de lettreur), cris et voix de monstre en Bangers. Les deux polices sont sous licence SIL OFL 1.1.

use ab_glyph::{Font, FontRef, GlyphId};
use bd_core::BalloonKind;

const PATRICK_HAND: &[u8] = include_bytes!("../../../assets/fonts/PatrickHand-Regular.ttf");
const BANGERS: &[u8] = include_bytes!("../../../assets/fonts/Bangers-Regular.ttf");

/// Corps du texte (hauteur de l'em) en mm, selon le type de bulle.
pub fn default_size_mm(kind: BalloonKind) -> f32 {
    match kind {
        BalloonKind::Shout => 4.4,
        BalloonKind::Sfx => 9.0,
        BalloonKind::Caption => 3.5,
        BalloonKind::Monster => 4.3,
        BalloonKind::Shaky => 3.4,
        _ => 3.7,
    }
}

/// Les polices du lettrage.
pub struct Lettering {
    dialogue: FontRef<'static>,
    shout: FontRef<'static>,
}

/// Un glyphe et son avance, en mm.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlacedGlyph {
    pub id: GlyphId,
    pub advance: f32,
}

/// Un bloc de texte mis en lignes, en mm.
#[derive(Debug, Clone)]
pub struct TextBlock {
    /// Lignes après césure, dans l'ordre.
    pub lines: Vec<String>,
    /// Corps du texte, en mm.
    pub size_mm: f32,
    /// Interligne, en mm.
    pub line_height_mm: f32,
    /// Largeur de la ligne la plus longue, en mm.
    pub width_mm: f32,
    /// Hauteur totale du bloc, en mm.
    pub height_mm: f32,
    /// Type de bulle, qui décide de la police.
    pub kind: BalloonKind,
}

impl Default for Lettering {
    fn default() -> Self {
        Self::new()
    }
}

impl Lettering {
    /// Charge les polices embarquées (Patrick Hand pour les dialogues, Bangers pour les cris).
    ///
    /// # Panics
    ///
    /// Jamais en pratique : les polices sont incluses à la compilation et vérifiées par les
    /// tests.
    pub fn new() -> Self {
        Self {
            dialogue: FontRef::try_from_slice(PATRICK_HAND).expect("police Patrick Hand valide"),
            shout: FontRef::try_from_slice(BANGERS).expect("police Bangers valide"),
        }
    }

    pub(crate) fn font(&self, kind: BalloonKind) -> &FontRef<'static> {
        if matches!(
            kind,
            BalloonKind::Shout | BalloonKind::Sfx | BalloonKind::Monster
        ) {
            &self.shout
        } else {
            &self.dialogue
        }
    }

    /// Graisse simulée (épaisseur du trait ajouté autour des lettres, en em).
    pub(crate) fn embolden(kind: BalloonKind) -> f32 {
        if matches!(
            kind,
            BalloonKind::Shout | BalloonKind::Sfx | BalloonKind::Monster
        ) {
            0.0
        } else {
            0.045
        }
    }

    pub(crate) fn line_factor(kind: BalloonKind) -> f32 {
        if matches!(
            kind,
            BalloonKind::Shout | BalloonKind::Sfx | BalloonKind::Monster
        ) {
            1.0
        } else {
            1.08
        }
    }

    /// Largeur d'une ligne en mm.
    pub fn line_width(&self, kind: BalloonKind, text: &str, size_mm: f32) -> f32 {
        let w: f32 = self
            .glyphs(kind, text, size_mm)
            .iter()
            .map(|g| g.advance)
            .sum();
        w + size_mm * Self::embolden(kind)
    }

    /// Glyphes d'une ligne, avec leur avance (crénage compris) en mm.
    pub(crate) fn glyphs(&self, kind: BalloonKind, text: &str, size_mm: f32) -> Vec<PlacedGlyph> {
        let font = self.font(kind);
        let scale = size_mm / font.units_per_em().unwrap_or(1000.0);
        let mut out: Vec<PlacedGlyph> = Vec::with_capacity(text.len());
        let mut prev: Option<GlyphId> = None;
        for c in text.chars() {
            // Espace fine insécable : rendue comme une demi-espace si la police ne l'a pas.
            let (id, factor) = match c {
                '\u{202F}' if font.glyph_id(c).0 == 0 => (font.glyph_id(' '), 0.5),
                _ => (font.glyph_id(c), 1.0),
            };
            if let (Some(p), Some(last)) = (prev, out.last_mut()) {
                last.advance += font.kern_unscaled(p, id) * scale;
            }
            out.push(PlacedGlyph {
                id,
                advance: font.h_advance_unscaled(id) * scale * factor,
            });
            prev = Some(id);
        }
        out
    }

    /// Met le texte en lignes d'au plus `max_width` mm, au corps donné.
    pub fn layout(&self, kind: BalloonKind, text: &str, size_mm: f32, max_width: f32) -> TextBlock {
        let text = prepare(text);
        let mut lines: Vec<String> = Vec::new();
        for paragraph in text.split('\n') {
            let mut cur = String::new();
            for word in paragraph.split(' ').filter(|w| !w.is_empty()) {
                let trial = if cur.is_empty() {
                    word.to_owned()
                } else {
                    format!("{cur} {word}")
                };
                if cur.is_empty() || self.line_width(kind, &trial, size_mm) <= max_width {
                    cur = trial;
                } else {
                    lines.push(std::mem::take(&mut cur));
                    word.clone_into(&mut cur);
                }
            }
            lines.push(cur);
        }
        let lh = size_mm * Self::line_factor(kind);
        let width = lines
            .iter()
            .map(|l| self.line_width(kind, l, size_mm))
            .fold(0.0, f32::max);
        TextBlock {
            height_mm: lh * lines.len() as f32,
            lines,
            size_mm,
            line_height_mm: lh,
            width_mm: width,
            kind,
        }
    }

    /// Met le texte en lignes en cherchant une forme équilibrée (ni trop large, ni trop
    /// haute) pour une bulle : c'est ce qui donne des bulles rondes plutôt qu'en bandeau.
    pub fn balanced(
        &self,
        kind: BalloonKind,
        text: &str,
        size_mm: f32,
        max_width: f32,
    ) -> TextBlock {
        let one_line = self.line_width(kind, &prepare(text), size_mm);
        if kind == BalloonKind::Caption {
            // Récitatif : bandeau large, peu de lignes.
            return self.layout(kind, text, size_mm, max_width.max(size_mm * 8.0));
        }
        // Largeur visée : bloc environ 2,2 fois plus large que haut.
        let lh = size_mm * Self::line_factor(kind);
        let ideal = (one_line * lh * 2.2).sqrt().max(size_mm * 5.0);
        let target = ideal.min(max_width);
        let mut best = self.layout(kind, text, size_mm, target);
        // Évite une dernière ligne orpheline trop courte.
        for extra in [1.08, 1.16, 1.25] {
            let candidate = self.layout(kind, text, size_mm, (target * extra).min(max_width));
            if candidate.lines.len() < best.lines.len() {
                best = candidate;
                break;
            }
        }
        best
    }

    /// Le plus grand corps (≤ `size_mm`) qui fait tenir le texte dans la boîte.
    pub fn fit(&self, kind: BalloonKind, text: &str, size_mm: f32, w: f32, h: f32) -> TextBlock {
        let mut size = size_mm;
        loop {
            let block = self.layout(kind, text, size, w);
            if (block.height_mm <= h && block.width_mm <= w * 1.02) || size <= 1.6 {
                return block;
            }
            size *= 0.95;
        }
    }
}

/// Texte en capitales, espaces insécables françaises avant la ponctuation haute.
pub fn prepare(text: &str) -> String {
    let upper = text.to_uppercase();
    let mut out = String::with_capacity(upper.len());
    let chars: Vec<char> = upper.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c == ' ' && matches!(chars.get(i + 1), Some('!' | '?' | ':' | ';' | '»')) {
            out.push('\u{202F}');
        } else {
            out.push(c);
        }
    }
    out
}
