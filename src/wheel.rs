//! Roue chromatique et harmonies, à la manière d'Adobe Color.

use crate::color::{from_hsv, rgb_to_ryb_hue, ryb_to_rgb_hue, to_hsv, Rgb};
use crate::theme;
use egui::{pos2, vec2, Color32, ColorImage, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Ui};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
    Analogous,
    Mono,
    Triad,
    Complementary,
    SplitComp,
    DoubleSplit,
    Square,
    Compound,
    Shades,
    Custom,
}

impl Rule {
    pub const ALL: [Rule; 10] = [
        Rule::Analogous,
        Rule::Mono,
        Rule::Triad,
        Rule::Complementary,
        Rule::SplitComp,
        Rule::DoubleSplit,
        Rule::Square,
        Rule::Compound,
        Rule::Shades,
        Rule::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Rule::Analogous => tr!("Analogue", "Analogous", "Análoga"),
            Rule::Mono => tr!("Monochrome", "Monochromatic", "Monocromática"),
            Rule::Triad => tr!("Triade", "Triad", "Tríade"),
            Rule::Complementary => tr!("Complémentaire", "Complementary", "Complementar"),
            Rule::SplitComp => tr!("Complémentaire divisée", "Split complementary", "Complementar dividida"),
            Rule::DoubleSplit => tr!("Double complémentaire divisée", "Double split complementary", "Complementar dupla dividida"),
            Rule::Square => tr!("Carré", "Square", "Quadrado"),
            Rule::Compound => tr!("Composée", "Compound", "Composta"),
            Rule::Shades => tr!("Nuances", "Shades", "Tons"),
            Rule::Custom => tr!("Personnalisé", "Custom", "Personalizada"),
        }
    }

    fn uses_spread(self) -> bool {
        matches!(self, Rule::Analogous | Rule::SplitComp | Rule::DoubleSplit | Rule::Compound)
    }

    /// Décalages de teinte (degrés RYB) du motif.
    fn pattern(self, s: f32) -> Vec<f32> {
        match self {
            Rule::Analogous => vec![0.0, s, -s, 2.0 * s, -2.0 * s, 3.0 * s, -3.0 * s, 4.0 * s],
            Rule::Mono | Rule::Shades | Rule::Custom => vec![0.0],
            Rule::Triad => vec![0.0, 120.0, 240.0],
            Rule::Complementary => vec![0.0, 180.0],
            Rule::SplitComp => vec![0.0, 180.0 - s, 180.0 + s],
            Rule::DoubleSplit => vec![0.0, -s, s, 180.0 - s, 180.0 + s],
            Rule::Square => vec![0.0, 90.0, 180.0, 270.0],
            Rule::Compound => vec![0.0, s, 180.0 + s, 180.0 - s * 0.5],
        }
    }
}

const MONO: [(f32, f32); 8] =
    [(1.0, 1.0), (0.55, 1.0), (1.0, 0.6), (0.3, 0.85), (0.8, 0.35), (0.15, 1.0), (0.6, 0.75), (1.0, 0.2)];
const SHADES: [f32; 8] = [1.0, 0.8, 0.6, 0.45, 0.3, 0.9, 0.7, 0.2];

#[derive(Clone, Copy, Debug)]
pub struct Pt {
    pub h_off: f32,
    pub s: f32,
    pub v: f32,
}

pub struct Wheel {
    pub rule: Rule,
    /// Teinte de base (angle RYB, degrés).
    pub base_h: f32,
    pub spread: f32,
    pub pts: Vec<Pt>,
    pub sel: usize,
    drag: Option<usize>,
    tex: Option<(TextureHandle, u8)>,
}

impl Default for Wheel {
    fn default() -> Self {
        let mut w = Wheel {
            rule: Rule::Analogous,
            base_h: 200.0,
            spread: 28.0,
            pts: vec![Pt { h_off: 0.0, s: 0.85, v: 0.95 }; 5],
            sel: 0,
            drag: None,
            tex: None,
        };
        w.apply(true);
        w
    }
}

impl Wheel {
    /// Couleurs dans l'ordre de la roue (pour un dégradé qui suit les teintes).
    pub fn colors(&self) -> Vec<Rgb> {
        let mut idx: Vec<usize> = (0..self.pts.len()).collect();
        match self.rule {
            Rule::Mono | Rule::Shades => idx.sort_by(|&a, &b| {
                crate::color::luma(self.color(a)).total_cmp(&crate::color::luma(self.color(b)))
            }),
            _ => idx.sort_by(|&a, &b| self.pts[a].h_off.total_cmp(&self.pts[b].h_off)),
        }
        idx.into_iter().map(|i| self.color(i)).collect()
    }

    pub fn color(&self, i: usize) -> Rgb {
        let p = self.pts[i];
        from_hsv(ryb_to_rgb_hue(self.base_h + p.h_off), p.s, p.v)
    }

    /// Recalcule les points selon la règle. `reset` : refait aussi saturation et luminosité.
    pub fn apply(&mut self, reset: bool) {
        let pat = self.rule.pattern(self.spread);
        let base = self.pts[0];
        let n = self.pts.len();
        for i in 0..n {
            let rep = (i / pat.len()) as i32;
            let p = &mut self.pts[i];
            match self.rule {
                Rule::Custom => {
                    if reset && i > 0 {
                        p.h_off = (i as f32 * 360.0 / n as f32) % 360.0;
                        p.s = base.s;
                        p.v = base.v;
                    }
                }
                Rule::Mono => {
                    let (sf, vf) = MONO[i % 8];
                    p.h_off = 0.0;
                    if i > 0 {
                        p.s = (base.s * sf).clamp(0.0, 1.0);
                        p.v = (base.v * vf).clamp(0.0, 1.0);
                    }
                }
                Rule::Shades => {
                    p.h_off = 0.0;
                    if i > 0 {
                        p.s = base.s;
                        p.v = (base.v * SHADES[i % 8]).clamp(0.0, 1.0);
                    }
                }
                _ => {
                    p.h_off = pat[i % pat.len()];
                    if reset && i > 0 {
                        p.s = base.s * 0.8f32.powi(rep);
                        p.v = (base.v * if rep == 0 { 1.0 } else { 0.65f32.powi(rep) }).clamp(0.0, 1.0);
                    }
                }
            }
        }
    }

    pub fn set_count(&mut self, n: usize) {
        let n = n.clamp(2, 12);
        let last = *self.pts.last().unwrap();
        self.pts.resize(n, last);
        self.sel = self.sel.min(n - 1);
        self.apply(true);
    }

    /// Place le point `i` à l'angle RYB `a` et à la saturation `s`.
    fn move_pt(&mut self, i: usize, a: f32, s: f32) {
        let cur = self.base_h + self.pts[i].h_off;
        let mut d = (a - cur).rem_euclid(360.0);
        if d > 180.0 {
            d -= 360.0;
        }
        if self.rule == Rule::Custom {
            if i == 0 {
                self.base_h += d;
                for p in self.pts.iter_mut().skip(1) {
                    p.h_off -= d;
                }
            } else {
                self.pts[i].h_off += d;
            }
        } else {
            self.base_h += d;
        }
        self.base_h = self.base_h.rem_euclid(360.0);
        self.pts[i].s = s.clamp(0.0, 1.0);
        self.apply(false);
    }

    /// Donne au point `i` une couleur exacte.
    pub fn set_color(&mut self, i: usize, c: Rgb) {
        let h = to_hsv(c);
        self.pts[i].v = h[2];
        self.move_pt(i, rgb_to_ryb_hue(h[0]), h[1]);
    }

    fn texture(&mut self, ui: &Ui, v: f32) -> TextureHandle {
        let q = (v * 100.0).round() as u8;
        if let Some((t, tq)) = &self.tex {
            if *tq == q {
                return t.clone();
            }
        }
        const S: usize = 400;
        let mut px = vec![Color32::TRANSPARENT; S * S];
        let r = S as f32 / 2.0;
        for y in 0..S {
            for x in 0..S {
                let dx = (x as f32 + 0.5 - r) / r;
                let dy = (y as f32 + 0.5 - r) / r;
                let d = (dx * dx + dy * dy).sqrt();
                if d > 1.0 + 1.5 / r {
                    continue;
                }
                let a = (-dy).atan2(dx).to_degrees();
                let c = from_hsv(ryb_to_rgb_hue(a), d.min(1.0), q as f32 / 100.0);
                let alpha = ((1.0 - d) * r + 0.5).clamp(0.0, 1.0);
                px[y * S + x] = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (alpha * 255.0) as u8);
            }
        }
        let img = ColorImage::new([S, S], px);
        let t = ui.ctx().load_texture("roue", img, TextureOptions::LINEAR);
        self.tex = Some((t.clone(), q));
        t
    }

    /// Dessine la roue. Renvoie vrai si les couleurs ont changé.
    pub fn wheel_ui(&mut self, ui: &mut Ui, size: f32) -> bool {
        let v = self.pts[self.sel].v;
        let tex = self.texture(ui, v);
        let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
        let c = rect.center();
        let rad = size / 2.0;
        let p = ui.painter_at(rect.expand(4.0));
        p.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);

        let pos_of = |w: &Wheel, i: usize| -> Pos2 {
            let a = (w.base_h + w.pts[i].h_off).to_radians();
            c + vec2(a.cos(), -a.sin()) * w.pts[i].s * rad
        };

        let mut changed = false;
        let mut hit_point = false;
        if resp.drag_started() || resp.clicked() {
            if let Some(m) = resp.interact_pointer_pos() {
                // Point le plus proche (les points du dessus d'abord).
                let hit = (0..self.pts.len())
                    .rev()
                    .map(|i| (i, pos_of(self, i).distance(m)))
                    .filter(|(_, d)| *d < 14.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i);
                if let Some(i) = hit {
                    self.sel = i;
                    hit_point = true;
                }
                self.drag = Some(self.sel);
            }
        }
        if let (Some(i), Some(m)) = (self.drag, resp.interact_pointer_pos()) {
            if resp.dragged() || (resp.clicked() && !hit_point) {
                let d = m - c;
                let a = (-d.y).atan2(d.x).to_degrees();
                self.move_pt(i, a, d.length() / rad);
                changed = true;
            }
        }
        if resp.drag_stopped() || resp.clicked() {
            self.drag = None;
        }

        // Rayons et points.
        for i in 0..self.pts.len() {
            p.line_segment([c, pos_of(self, i)], Stroke::new(1.0_f32, Color32::from_white_alpha(150)));
        }
        p.circle_filled(c, 3.0, Color32::from_white_alpha(180));
        for i in (0..self.pts.len()).rev() {
            let q = pos_of(self, i);
            let col = self.color(i);
            let r = if i == 0 { 12.0 } else { 9.0 };
            p.circle_filled(q, r + 2.0, Color32::from_black_alpha(140));
            p.circle_filled(q, r, Color32::from_rgb(col[0], col[1], col[2]));
            p.circle_stroke(q, r, Stroke::new(2.0_f32, Color32::WHITE));
            if i == self.sel {
                p.circle_stroke(q, r + 4.0, Stroke::new(2.0_f32, theme::ACCENT));
            }
        }
        changed
    }

    /// Boutons d'harmonie (icônes dessinées). Renvoie vrai si la règle a changé.
    pub fn rules_ui(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for r in Rule::ALL {
                let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
                let on = self.rule == r;
                let p = ui.painter();
                let bg = if on {
                    theme::ACCENT_DIM
                } else if resp.hovered() {
                    theme::HOVER
                } else {
                    theme::WIDGET
                };
                p.rect_filled(rect, 3.0, bg);
                if on {
                    p.rect_stroke(rect, 3.0, Stroke::new(1.0_f32, theme::ACCENT), egui::StrokeKind::Inside);
                }
                let c = rect.center();
                let rr = 12.0;
                let fg = if on { Color32::WHITE } else { theme::TEXT };
                p.circle_stroke(c, rr, Stroke::new(1.0_f32, fg.gamma_multiply(0.6)));
                let offs: Vec<(f32, f32)> = match r {
                    Rule::Mono => vec![(0.0, 1.0), (0.0, 0.6), (0.0, 0.3)],
                    Rule::Shades => vec![(0.0, 0.85)],
                    Rule::Custom => vec![(30.0, 0.8), (150.0, 0.5), (260.0, 0.9), (320.0, 0.4)],
                    _ => r.pattern(30.0).into_iter().map(|h| (h, 1.0)).collect(),
                };
                for (h, s) in offs {
                    let a = (90.0 + h as f32).to_radians();
                    let q = c + vec2(a.cos(), -a.sin()) * rr * s;
                    p.line_segment([c, q], Stroke::new(1.0_f32, fg));
                    p.circle_filled(q, 2.5, fg);
                }
                if resp.on_hover_text(r.label()).clicked() && !on {
                    self.rule = r;
                    self.apply(true);
                    changed = true;
                }
            }
        });
        if self.rule.uses_spread() {
            ui.horizontal(|ui| {
                ui.label(tr!("Écart", "Spread", "Abertura"));
                if ui.add(egui::Slider::new(&mut self.spread, 5.0..=90.0).suffix("°")).changed() {
                    self.apply(false);
                    changed = true;
                }
            });
        }
        changed
    }
}
