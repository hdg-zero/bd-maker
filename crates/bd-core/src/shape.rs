//! Forme des bulles et récitatifs, en mm sur la page.
//!
//! Le cœur décrit les contours (indépendamment de tout moteur de dessin) ; l'aperçu de
//! l'application et les exports les remplissent et les tracent à l'identique.
//!
//! - **Parole** : ellipse dont la queue courbe fait partie du même contour (pas de raccord).
//! - **Chuchotement** : même contour, tracé en pointillés.
//! - **Cri** : éclat à pointes irrégulières ; une pointe allongée sert de queue.
//! - **Pensée** : nuage à festons, et trois petites bulles vers le personnage.
//! - **Récitatif** : cartouche rectangulaire.

use crate::geometry::{Point, Rect};
use crate::model::{Balloon, BalloonKind};
use std::f32::consts::{FRAC_1_SQRT_2, PI, TAU};

/// Un segment de contour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    MoveTo(Point),
    LineTo(Point),
    QuadTo(Point, Point),
    CubicTo(Point, Point, Point),
    Close,
}

/// La forme complète d'une bulle.
#[derive(Debug, Clone, PartialEq)]
pub struct BalloonShape {
    /// Contour principal (bulle et queue d'un seul tenant).
    pub outline: Vec<Seg>,
    /// Formes annexes (petites bulles de pensée), remplies et tracées comme le contour.
    pub extras: Vec<Vec<Seg>>,
    /// Contour en pointillés (chuchotement).
    pub dashed: bool,
    /// Zone où poser le texte.
    pub text_box: Rect,
}

/// Rapport entre la taille d'une bulle et celle du bloc de texte qu'elle contient.
/// Sert à dimensionner une bulle à partir de son texte.
pub fn balloon_size_for_text(kind: BalloonKind, text_w: f32, text_h: f32) -> (f32, f32) {
    match kind {
        BalloonKind::Caption => (text_w + 5.2, text_h + 4.4),
        BalloonKind::Sfx => (text_w + 2.0, text_h + 2.0),
        BalloonKind::Shout => (text_w * 1.72 + 6.0, text_h * 1.75 + 6.0),
        BalloonKind::Thought => (text_w * 1.55 + 6.0, text_h * 1.6 + 6.0),
        BalloonKind::Speech | BalloonKind::Whisper => (text_w * 1.24 + 5.0, text_h * 1.3 + 4.4),
    }
}

/// Graine déterministe tirée de l'identifiant (les pointes d'un cri ne bougent pas
/// d'un rendu à l'autre).
fn seed(b: &Balloon) -> u32 {
    let bytes = b.id.0.as_bytes();
    let mut h: u32 = 2166136261;
    for &x in bytes {
        h = (h ^ x as u32).wrapping_mul(16777619);
    }
    h
}

fn jitter(seed: u32, i: usize) -> f32 {
    let mut x = seed ^ (i as u32).wrapping_mul(0x9E3779B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    (x % 1000) as f32 / 1000.0
}

struct Ellipse {
    c: Point,
    a: f32,
    b: f32,
}

impl Ellipse {
    fn of(r: &Rect) -> Self {
        Self {
            c: r.center(),
            a: r.width / 2.0,
            b: r.height / 2.0,
        }
    }

    fn at(&self, t: f32, k: f32) -> Point {
        Point::new(
            self.c.x + self.a * k * t.cos(),
            self.c.y + self.b * k * t.sin(),
        )
    }

    /// Point d'une « super-ellipse » (exposant 2,6) : plus pleine qu'une ellipse, elle
    /// épouse mieux un bloc de texte, comme les bulles tracées à la main.
    fn round_at(&self, t: f32) -> Point {
        const E: f32 = 2.0 / 2.6;
        let (c, s) = (t.cos(), t.sin());
        Point::new(
            self.c.x + self.a * c.signum() * c.abs().powf(E),
            self.c.y + self.b * s.signum() * s.abs().powf(E),
        )
    }

    /// Paramètre angulaire de la direction de `p`.
    fn param_toward(&self, p: Point) -> f32 {
        ((p.y - self.c.y) / self.b.max(0.01)).atan2((p.x - self.c.x) / self.a.max(0.01))
    }

    fn mean_radius(&self) -> f32 {
        (self.a + self.b) / 2.0
    }
}

fn sub(a: Point, b: Point) -> Point {
    Point::new(a.x - b.x, a.y - b.y)
}

fn lerp(a: Point, b: Point, t: f32) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn len(v: Point) -> f32 {
    (v.x * v.x + v.y * v.y).sqrt()
}

/// Ellipse approchée par quatre courbes de Bézier cubiques.
fn ellipse_path(c: Point, a: f32, b: f32) -> Vec<Seg> {
    const K: f32 = 0.552_284_8;
    let p = |x: f32, y: f32| Point::new(c.x + x, c.y + y);
    vec![
        Seg::MoveTo(p(a, 0.0)),
        Seg::CubicTo(p(a, b * K), p(a * K, b), p(0.0, b)),
        Seg::CubicTo(p(-a * K, b), p(-a, b * K), p(-a, 0.0)),
        Seg::CubicTo(p(-a, -b * K), p(-a * K, -b), p(0.0, -b)),
        Seg::CubicTo(p(a * K, -b), p(a, -b * K), p(a, 0.0)),
        Seg::Close,
    ]
}

/// Courbe de la queue : de `from` jusqu'à la pointe, légèrement incurvée.
fn tail_control(from: Point, tip: Point, bend: f32) -> Point {
    let d = sub(tip, from);
    let l = len(d).max(0.01);
    let n = Point::new(-d.y / l, d.x / l);
    let m = lerp(from, tip, 0.5);
    Point::new(m.x + n.x * bend * l, m.y + n.y * bend * l)
}

/// Vrai si le point visé par la queue n'est pas au cœur de la bulle (sinon : pas de queue).
fn outside(b: &Balloon, t: Point) -> bool {
    let e = Ellipse::of(&b.frame);
    let dx = (t.x - e.c.x) / e.a.max(0.01);
    let dy = (t.y - e.c.y) / e.b.max(0.01);
    dx * dx + dy * dy > 0.36
}

/// La queue s'arrête avant la bouche du personnage (elle la désigne sans la toucher)
/// et ne dépasse pas une longueur raisonnable.
fn shorten_tail(e: &Ellipse, theta: f32, tip: Point) -> Point {
    let edge = e.at(theta, 1.0);
    let n = Point::new(
        (tip.x - e.c.x) / e.a.max(0.01),
        (tip.y - e.c.y) / e.b.max(0.01),
    );
    if n.x * n.x + n.y * n.y < 1.1 {
        // Point visé dans la bulle ou tout contre : courte queue vers l'extérieur.
        let out = sub(edge, e.c);
        let lo = len(out).max(0.01);
        return Point::new(edge.x + out.x / lo * 4.5, edge.y + out.y / lo * 4.5);
    }
    let d = sub(tip, edge);
    let l = len(d);
    if l < 0.01 {
        return tip;
    }
    let target = (l * 0.82).min(16.0).max(l.min(5.0));
    // Une queue doit se voir : au moins 4 mm hors de la bulle.
    let target = target.max(4.0);
    lerp(edge, tip, target / l)
}

fn speech(b: &Balloon) -> Vec<Seg> {
    let e = Ellipse::of(&b.frame);
    let Some(tip) = b.tail.filter(|t| outside(b, *t)) else {
        let mut out = vec![Seg::MoveTo(e.round_at(0.0))];
        out.extend((1..96).map(|i| Seg::LineTo(e.round_at(TAU * i as f32 / 96.0))));
        out.push(Seg::Close);
        return out;
    };
    let theta = e.param_toward(tip);
    let tip = shorten_tail(&e, theta, tip);
    // Base de la queue, en angle.
    let base = (e.a.min(e.b) * 0.5).clamp(2.4, 5.0);
    let delta = (base / 2.0 / e.mean_radius()).min(0.6);
    // Courbure de la queue, vers le côté opposé au centre de la page de la bulle.
    let bend = if (tip.x - e.c.x) >= 0.0 { 0.12 } else { -0.12 };
    let steps = 96;
    let start = theta + delta;
    let end = theta + TAU - delta;
    let mut out = vec![Seg::MoveTo(e.round_at(start))];
    for i in 1..=steps {
        let t = start + (end - start) * i as f32 / steps as f32;
        out.push(Seg::LineTo(e.round_at(t)));
    }
    let left = e.round_at(end);
    let right = e.round_at(start);
    out.push(Seg::QuadTo(tail_control(left, tip, bend), tip));
    out.push(Seg::QuadTo(tail_control(tip, right, bend), right));
    out.push(Seg::Close);
    out
}

fn shout(b: &Balloon) -> Vec<Seg> {
    let e = Ellipse::of(&b.frame);
    let s = seed(b);
    let perimeter = PI * (e.a + e.b);
    let spikes = ((perimeter / 7.0).round() as usize).clamp(9, 28);
    let n = spikes * 2;
    let tip = b
        .tail
        .filter(|t| outside(b, *t))
        .map(|t| shorten_tail(&e, e.param_toward(t), t));
    let tail_index = tip.map(|t| {
        let theta = e.param_toward(t).rem_euclid(TAU);
        ((theta / TAU * spikes as f32).round() as usize % spikes) * 2
    });
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let t = TAU * i as f32 / n as f32 + (jitter(s, i + 100) - 0.5) * 0.12;
        let p = if Some(i) == tail_index {
            tip.unwrap_or_default()
        } else if i % 2 == 0 {
            e.at(t, 1.0 + jitter(s, i) * 0.1)
        } else {
            e.at(t, 0.8 + jitter(s, i) * 0.06)
        };
        pts.push(p);
    }
    let mut out = vec![Seg::MoveTo(pts[0])];
    out.extend(pts[1..].iter().map(|&p| Seg::LineTo(p)));
    out.push(Seg::Close);
    out
}

fn cloud(b: &Balloon) -> Vec<Seg> {
    let e = Ellipse::of(&b.frame);
    let s = seed(b);
    let perimeter = PI * (e.a + e.b);
    let bumps = ((perimeter / 9.0).round() as usize).clamp(7, 16);
    let k = 0.86;
    let mut out = Vec::new();
    let pt = |i: usize| e.at(TAU * i as f32 / bumps as f32, k);
    out.push(Seg::MoveTo(pt(0)));
    for i in 0..bumps {
        let a = pt(i);
        let c = pt(i + 1);
        let mid = TAU * (i as f32 + 0.5) / bumps as f32;
        let ctrl = e.at(mid, 1.0 + 0.22 + jitter(s, i) * 0.08);
        // Deux quadratiques pour un feston bien rond.
        let m = lerp(e.at(mid, 1.02), ctrl, 0.2);
        out.push(Seg::QuadTo(lerp(a, ctrl, 0.65), m));
        out.push(Seg::QuadTo(lerp(c, ctrl, 0.65), c));
    }
    out.push(Seg::Close);
    out
}

fn thought_trail(b: &Balloon) -> Vec<Vec<Seg>> {
    let Some(tip) = b.tail.filter(|t| outside(b, *t)) else {
        return Vec::new();
    };
    let e = Ellipse::of(&b.frame);
    let edge = e.at(e.param_toward(tip), 1.05);
    [(0.25, 2.0), (0.55, 1.4), (0.82, 0.9)]
        .iter()
        .map(|&(t, r)| {
            let c = lerp(edge, tip, t);
            ellipse_path(c, r * 1.2, r)
        })
        .collect()
}

fn rect_path(r: &Rect) -> Vec<Seg> {
    vec![
        Seg::MoveTo(Point::new(r.x, r.y)),
        Seg::LineTo(Point::new(r.right(), r.y)),
        Seg::LineTo(Point::new(r.right(), r.bottom())),
        Seg::LineTo(Point::new(r.x, r.bottom())),
        Seg::Close,
    ]
}

fn inset(r: &Rect, k: f32, pad: f32) -> Rect {
    let w = r.width * k - 2.0 * pad;
    let h = r.height * k - 2.0 * pad;
    let c = r.center();
    Rect::new(c.x - w / 2.0, c.y - h / 2.0, w.max(1.0), h.max(1.0))
}

/// Calcule la forme d'une bulle.
pub fn balloon_shape(b: &Balloon) -> BalloonShape {
    let f = &b.frame;
    match b.kind {
        BalloonKind::Sfx => BalloonShape {
            outline: Vec::new(),
            extras: Vec::new(),
            dashed: false,
            text_box: inset(f, 1.0, 1.0),
        },
        BalloonKind::Caption => BalloonShape {
            outline: rect_path(f),
            extras: Vec::new(),
            dashed: false,
            text_box: inset(f, 1.0, 2.0),
        },
        BalloonKind::Speech | BalloonKind::Whisper => BalloonShape {
            outline: speech(b),
            extras: Vec::new(),
            dashed: b.kind == BalloonKind::Whisper,
            text_box: inset(f, 0.766, 0.4),
        },
        BalloonKind::Shout => BalloonShape {
            outline: shout(b),
            extras: Vec::new(),
            dashed: false,
            text_box: inset(f, 0.8 * FRAC_1_SQRT_2 * 1.04, 0.3),
        },
        BalloonKind::Thought => BalloonShape {
            outline: cloud(b),
            extras: thought_trail(b),
            dashed: false,
            text_box: inset(f, 0.86 * FRAC_1_SQRT_2 * 1.04, 0.3),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::BalloonId;

    fn balloon(kind: BalloonKind, tail: Option<Point>) -> Balloon {
        Balloon {
            id: BalloonId::new(),
            kind,
            frame: Rect::new(10.0, 10.0, 40.0, 20.0),
            tail,
            text: "Bonjour".into(),
            speaker: None,
            angle: 0.0,
            color: None,
        }
    }

    fn points(segs: &[Seg]) -> Vec<Point> {
        segs.iter()
            .filter_map(|s| match *s {
                Seg::MoveTo(p) | Seg::LineTo(p) => Some(p),
                Seg::QuadTo(_, p) | Seg::CubicTo(_, _, p) => Some(p),
                Seg::Close => None,
            })
            .collect()
    }

    #[test]
    fn tails_reach_the_speaker() {
        let tip = Point::new(20.0, 50.0);
        for kind in [
            BalloonKind::Speech,
            BalloonKind::Shout,
            BalloonKind::Whisper,
        ] {
            let b = balloon(kind, Some(tip));
            let s = balloon_shape(&b);
            // La queue sort de la bulle en direction du personnage, sans l'atteindre.
            let c = b.frame.center();
            let far = points(&s.outline)
                .into_iter()
                .max_by(|p, q| len(sub(*p, c)).total_cmp(&len(sub(*q, c))))
                .unwrap();
            assert!(far.y > b.frame.bottom() + 4.0, "{kind:?} {far:?}");
            assert!(len(sub(far, tip)) > 1.0, "{kind:?}");
            assert!(s.text_box.is_valid());
        }
        let s = balloon_shape(&balloon(BalloonKind::Thought, Some(tip)));
        assert_eq!(s.extras.len(), 3);
    }

    #[test]
    fn text_box_stays_inside_balloon() {
        for kind in [
            BalloonKind::Speech,
            BalloonKind::Shout,
            BalloonKind::Thought,
            BalloonKind::Caption,
            BalloonKind::Sfx,
        ] {
            let b = balloon(kind, None);
            let s = balloon_shape(&b);
            assert!(b.frame.contains_rect(&s.text_box), "{kind:?}");
        }
    }
}
