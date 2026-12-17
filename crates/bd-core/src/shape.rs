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
//! - **Carrée** : rectangle à coins arrondis, queue droite.
//! - **Radio** : contour de parole, queue en éclair (téléphone, écran, robot).
//! - **Tremblante** : contour ondulé (voix faible, peur, froid).
//! - **Glaciale** : stalactites pendues sous la bulle.
//! - **Monstre** : contour irrégulier qui dégouline, fond noir.

use crate::geometry::{Point, Rect};
use crate::model::{Balloon, BalloonKind};
use std::f32::consts::{FRAC_1_SQRT_2, PI, TAU};

/// Un segment de contour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    /// Début d'un sous-contour.
    MoveTo(Point),
    /// Segment droit jusqu'au point.
    LineTo(Point),
    /// Courbe de Bézier quadratique (point de contrôle, arrivée).
    QuadTo(Point, Point),
    /// Courbe de Bézier cubique (deux points de contrôle, arrivée).
    CubicTo(Point, Point, Point),
    /// Ferme le sous-contour courant.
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
        BalloonKind::Boxed => (text_w * 1.08 + 5.0, text_h * 1.12 + 4.0),
        BalloonKind::Monster => (text_w * 1.32 + 6.0, text_h * 1.4 + 5.0),
        BalloonKind::Speech
        | BalloonKind::Whisper
        | BalloonKind::Radio
        | BalloonKind::Shaky
        | BalloonKind::Icy => (text_w * 1.24 + 5.0, text_h * 1.3 + 4.4),
    }
}

/// Graine déterministe tirée de l'identifiant (les pointes d'un cri ne bougent pas
/// d'un rendu à l'autre).
fn seed(b: &Balloon) -> u32 {
    let bytes = b.id.0.as_bytes();
    let mut h: u32 = 2166136261;
    for &x in bytes {
        h = (h ^ u32::from(x)).wrapping_mul(16777619);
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
        self.super_at(t, 2.6, 1.0)
    }

    /// Point d'une super-ellipse d'exposant `n`, à `k` fois le rayon.
    fn super_at(&self, t: f32, n: f32, k: f32) -> Point {
        let e = 2.0 / n;
        let (c, s) = (t.cos(), t.sin());
        Point::new(
            self.c.x + self.a * k * c.signum() * c.abs().powf(e),
            self.c.y + self.b * k * s.signum() * s.abs().powf(e),
        )
    }

    /// Paramètre angulaire de la direction de `p`.
    fn param_toward(&self, p: Point) -> f32 {
        ((p.y - self.c.y) / self.b.max(0.01)).atan2((p.x - self.c.x) / self.a.max(0.01))
    }

    fn mean_radius(&self) -> f32 {
        f32::midpoint(self.a, self.b)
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

/// Bord de la bulle à l'angle `t`, selon son type.
fn body_at(kind: BalloonKind, e: &Ellipse, s: u32, t: f32) -> Point {
    match kind {
        // Coins arrondis : super-ellipse très « carrée ».
        BalloonKind::Boxed => e.super_at(t, 9.0, 1.0),
        // Ondulation régulière et serrée.
        BalloonKind::Shaky => {
            let waves = (PI * (e.a + e.b) / 3.6).round().max(8.0);
            e.super_at(t, 2.6, 0.955 + 0.045 * (t * waves).sin())
        }
        // Bosses lentes et irrégulières.
        BalloonKind::Monster => {
            let phase = jitter(s, 7) * TAU;
            let k = 0.93 + 0.04 * (t * 3.0 + phase).sin() + 0.03 * (t * 5.0 + phase * 1.7).sin();
            e.super_at(t, 2.4, k)
        }
        _ => e.round_at(t),
    }
}

/// Pendants sous la bulle : stalactites (glaciale) ou coulures (monstre). Remplace
/// certains points du bas du contour par une pointe vers le bas.
fn hang(kind: BalloonKind, e: &Ellipse, s: u32, pts: &mut [Point], ts: &[f32]) {
    let (every, short, long) = match kind {
        BalloonKind::Icy => (4, 2.2, 4.6),
        BalloonKind::Monster => (9, 1.8, 4.2),
        _ => return,
    };
    let n = pts.len();
    let mut k = 0;
    for i in 2..n.saturating_sub(2) {
        // Seulement sur le bas de la bulle, loin des bords latéraux.
        if ts[i].sin() < 0.55 {
            continue;
        }
        k += 1;
        if k % every != every / 2 {
            continue;
        }
        let l = short + (long - short) * jitter(s, i + 300);
        let l = l.min(e.b * 0.9);
        pts[i] = Point::new(pts[i].x, pts[i].y + l);
    }
}

/// Bulle de parole et ses variantes : contour d'un seul tenant avec la queue.
fn speech(b: &Balloon) -> Vec<Seg> {
    let e = Ellipse::of(&b.frame);
    let s = seed(b);
    let steps = 96;
    let tip = b.tail.filter(|t| outside(b, *t));
    let theta = tip.map_or(0.0, |t| e.param_toward(t));
    // Base de la queue, en angle.
    let base = (e.a.min(e.b) * 0.5).clamp(2.4, 5.0);
    let delta = if tip.is_some() {
        (base / 2.0 / e.mean_radius()).min(0.6)
    } else {
        0.0
    };
    let start = theta + delta;
    let end = theta + TAU - delta;
    let n = if tip.is_some() { steps + 1 } else { steps };
    let ts: Vec<f32> = (0..n)
        .map(|i| start + (end - start) * i as f32 / steps as f32)
        .collect();
    let mut pts: Vec<Point> = ts.iter().map(|&t| body_at(b.kind, &e, s, t)).collect();
    hang(b.kind, &e, s, &mut pts, &ts);
    let mut out = vec![Seg::MoveTo(pts[0])];
    if b.kind == BalloonKind::Monster {
        // Contour adouci : quadratiques par les milieux.
        for w in pts.windows(2).skip(1) {
            out.push(Seg::QuadTo(w[0], lerp(w[0], w[1], 0.5)));
        }
        out.push(Seg::LineTo(pts[n - 1]));
    } else {
        out.extend(pts[1..].iter().map(|&p| Seg::LineTo(p)));
    }
    let Some(tip) = tip else {
        out.push(Seg::Close);
        return out;
    };
    let tip = shorten_tail(&e, theta, tip);
    let left = pts[n - 1];
    let right = pts[0];
    match b.kind {
        BalloonKind::Radio => out.extend(lightning(left, right, tip)),
        BalloonKind::Boxed => {
            out.push(Seg::LineTo(tip));
            out.push(Seg::LineTo(right));
        }
        _ => {
            // Courbure de la queue, vers l'extérieur.
            let bend = if (tip.x - e.c.x) >= 0.0 { 0.12 } else { -0.12 };
            out.push(Seg::QuadTo(tail_control(left, tip, bend), tip));
            out.push(Seg::QuadTo(tail_control(tip, right, bend), right));
        }
    }
    out.push(Seg::Close);
    out
}

/// Queue en éclair : un zigzag qui s'affine de la base jusqu'à la pointe.
fn lightning(left: Point, right: Point, tip: Point) -> Vec<Seg> {
    let m = lerp(left, right, 0.5);
    let d = sub(tip, m);
    let l = len(d).max(0.01);
    let nrm = Point::new(-d.y / l, d.x / l);
    let half = len(sub(right, left)) / 2.0;
    let zig = (l * 0.2).clamp(1.8, 3.4);
    // Points de la ligne médiane, décalés alternativement.
    let mids: Vec<(Point, f32)> = [(0.34, 1.0), (0.67, -1.0)]
        .iter()
        .map(|&(t, side)| {
            let c = lerp(m, tip, t);
            (
                Point::new(c.x + nrm.x * zig * side, c.y + nrm.y * zig * side),
                1.0 - t,
            )
        })
        .collect();
    // Côté gauche en descendant, côté droit en remontant.
    let side = |c: Point, w: f32, sign: f32| {
        let off = (half * w).max(0.6) * sign;
        Point::new(c.x + nrm.x * off, c.y + nrm.y * off)
    };
    // `left` est du côté +nrm ou -nrm selon le sens du contour.
    let sign = if (left.x - m.x) * nrm.x + (left.y - m.y) * nrm.y >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let mut out = Vec::new();
    for &(c, w) in &mids {
        out.push(Seg::LineTo(side(c, w, sign)));
    }
    out.push(Seg::LineTo(tip));
    for &(c, w) in mids.iter().rev() {
        out.push(Seg::LineTo(side(c, w, -sign)));
    }
    out.push(Seg::LineTo(right));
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
        BalloonKind::Speech
        | BalloonKind::Whisper
        | BalloonKind::Radio
        | BalloonKind::Shaky
        | BalloonKind::Icy => BalloonShape {
            outline: speech(b),
            extras: Vec::new(),
            dashed: b.kind == BalloonKind::Whisper,
            text_box: inset(f, 0.766, 0.4),
        },
        BalloonKind::Boxed => BalloonShape {
            outline: speech(b),
            extras: Vec::new(),
            dashed: false,
            text_box: inset(f, 0.9, 0.6),
        },
        BalloonKind::Monster => BalloonShape {
            outline: speech(b),
            extras: Vec::new(),
            dashed: false,
            text_box: inset(f, 0.72, 0.4),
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
                Seg::MoveTo(p) | Seg::LineTo(p) | Seg::QuadTo(_, p) | Seg::CubicTo(_, _, p) => {
                    Some(p)
                }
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
            BalloonKind::Boxed,
            BalloonKind::Radio,
            BalloonKind::Shaky,
            BalloonKind::Icy,
            BalloonKind::Monster,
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
        for kind in BalloonKind::ALL {
            let b = balloon(kind, None);
            let s = balloon_shape(&b);
            assert!(b.frame.contains_rect(&s.text_box), "{kind:?}");
        }
    }
}
