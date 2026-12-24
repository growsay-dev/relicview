//! Placeholder icons drawn with egui's painter (no image files). Each fits a square rect
//! and is drawn in one color, so it follows the theme and selection state.

use std::f32::consts::TAU;

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Menu,
    /// "<", for going back.
    Back,
    /// ">", for going forward.
    Forward,
    Warframe,
    Relic,
    /// A clock face, for the Game state page.
    Clock,
    Search,
    Wiki,
    Settings,
}

pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) / 2.0;
    // Map icon space (-1..1 on both axes) to the rect.
    let p = |x: f32, y: f32| -> Pos2 { pos2(c.x + x * r, c.y + y * r) };
    let stroke = |w: f32| Stroke::new(w * r, color);

    match icon {
        Icon::Menu => {
            for y in [-0.55, 0.0, 0.55] {
                painter.line_segment([p(-0.8, y), p(0.8, y)], stroke(0.16));
            }
        }
        Icon::Back | Icon::Forward => {
            // A chevron; Forward is Back mirrored.
            let side = if icon == Icon::Back { 1.0 } else { -1.0 };
            let pts = vec![
                p(0.35 * side, -0.7),
                p(-0.35 * side, 0.0),
                p(0.35 * side, 0.7),
            ];
            painter.add(Shape::line(pts, stroke(0.2)));
        }
        Icon::Warframe => {
            // A plain angular "W".
            let pts = vec![
                p(-0.9, -0.6),
                p(-0.45, 0.65),
                p(0.0, -0.2),
                p(0.45, 0.65),
                p(0.9, -0.6),
            ];
            painter.add(Shape::line(pts, stroke(0.2)));
        }
        Icon::Relic => {
            // A faceted, elongated hexagon.
            let outer = vec![
                p(0.0, -0.95),
                p(0.62, -0.42),
                p(0.62, 0.42),
                p(0.0, 0.95),
                p(-0.62, 0.42),
                p(-0.62, -0.42),
            ];
            painter.add(Shape::closed_line(outer, stroke(0.13)));
            let facets = vec![p(-0.62, -0.42), p(0.0, -0.05), p(0.62, -0.42)];
            painter.add(Shape::line(facets, stroke(0.1)));
            painter.line_segment([p(0.0, -0.05), p(0.0, 0.95)], stroke(0.1));
        }
        Icon::Clock => {
            painter.circle_stroke(c, 0.85 * r, stroke(0.14));
            // Hour hand toward ten o'clock, minute hand straight up.
            painter.line_segment([c, p(-0.3, -0.25)], stroke(0.14));
            painter.line_segment([c, p(0.0, -0.6)], stroke(0.12));
        }
        Icon::Search => {
            painter.circle_stroke(p(-0.15, -0.15), 0.52 * r, stroke(0.16));
            painter.line_segment([p(0.24, 0.24), p(0.85, 0.85)], stroke(0.22));
        }
        Icon::Wiki => {
            // An open book: two pages meeting at the spine, with a few text lines.
            let left = vec![p(0.0, -0.55), p(-0.9, -0.75), p(-0.9, 0.6), p(0.0, 0.8)];
            let right = vec![p(0.0, -0.55), p(0.9, -0.75), p(0.9, 0.6), p(0.0, 0.8)];
            painter.add(Shape::closed_line(left, stroke(0.12)));
            painter.add(Shape::closed_line(right, stroke(0.12)));
            for (i, y) in [-0.3, 0.0, 0.3].into_iter().enumerate() {
                let w = if i == 2 { 0.4 } else { 0.6 };
                painter.line_segment([p(-0.75, y), p(-0.75 + w, y + 0.03)], stroke(0.08));
                painter.line_segment([p(0.15, y + 0.03), p(0.15 + w, y)], stroke(0.08));
            }
        }
        Icon::Settings => {
            // Gear: a ring with eight teeth; the hole is left unpainted.
            painter.circle_stroke(c, 0.5 * r, stroke(0.26));
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                let (s, co) = a.sin_cos();
                painter.line_segment([p(co * 0.6, s * 0.6), p(co * 0.95, s * 0.95)], stroke(0.28));
            }
        }
    }
}
