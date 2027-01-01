//! Ícones de linha estilo Lucide (grade 24×24, traço 2) desenhados com o
//! `Painter` do egui — sem emoji nem glifos que possam faltar na fonte.
//! Tamanho óptico padrão de 15–16px nos botões; sem animação (ações usadas
//! dezenas de vezes ao dia mudam de estado na hora, sem enfeite).

use egui::{Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, vec2};

/// Ícones usados em botões e marcadores da interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Search,
    Star,
    GripVertical,
    Copy,
    ArrowUp,
    ArrowDown,
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    ChevronDown,
    Play,
    Music,
    Image,
    Type,
    Video,
    X,
    Check,
    Plus,
    Minus,
    WindowMaximize,
}

/// Coordenadas da grade 24×24 mapeadas para um retângulo da tela.
struct Grid {
    origin: Pos2,
    scale: f32,
}

impl Grid {
    fn new(rect: Rect) -> Self {
        let scale = rect.width().min(rect.height()) / 24.0;
        let size = vec2(24.0 * scale, 24.0 * scale);
        Self {
            origin: rect.center() - size * 0.5,
            scale,
        }
    }

    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x * self.scale, y * self.scale)
    }

    fn width(&self) -> f32 {
        2.0 * self.scale
    }
}

fn stroke_path(painter: &Painter, grid: &Grid, points: &[(f32, f32)], color: Color32, close: bool) {
    let mut pts: Vec<Pos2> = points.iter().map(|&(x, y)| grid.at(x, y)).collect();
    if close
        && pts.first() != pts.last()
        && let Some(first) = pts.first().copied()
    {
        pts.push(first);
    }
    painter.add(Shape::line(pts, Stroke::new(grid.width(), color)));
}

fn stroke_line(painter: &Painter, grid: &Grid, a: (f32, f32), b: (f32, f32), color: Color32) {
    stroke_path(painter, grid, &[a, b], color, false);
}

fn stroke_circle(painter: &Painter, grid: &Grid, center: (f32, f32), radius: f32, color: Color32) {
    painter.circle_stroke(
        grid.at(center.0, center.1),
        radius * grid.scale,
        Stroke::new(grid.width(), color),
    );
}

fn fill_circle(painter: &Painter, grid: &Grid, center: (f32, f32), radius: f32, color: Color32) {
    painter.circle_filled(grid.at(center.0, center.1), radius * grid.scale, color);
}

fn stroke_rect(painter: &Painter, grid: &Grid, min: (f32, f32), max: (f32, f32), color: Color32) {
    let rect = Rect::from_min_max(grid.at(min.0, min.1), grid.at(max.0, max.1));
    painter.rect_stroke(
        rect,
        2.0 * grid.scale,
        Stroke::new(grid.width(), color),
        egui::StrokeKind::Inside,
    );
}

const STAR_POINTS: [(f32, f32); 10] = [
    (12.0, 2.0),
    (15.09, 8.26),
    (22.0, 9.27),
    (17.0, 14.14),
    (18.18, 21.02),
    (12.0, 17.77),
    (5.82, 21.02),
    (7.0, 14.14),
    (2.0, 9.27),
    (9.91, 8.26),
];

/// Desenha o ícone centrado em `rect` (grade 24×24). `filled` vale para
/// estrela (preenchida) e demais ícones sólidos.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32, filled: bool) {
    let grid = Grid::new(rect);
    match icon {
        Icon::Search => {
            stroke_circle(painter, &grid, (11.0, 11.0), 8.0, color);
            stroke_line(painter, &grid, (21.0, 21.0), (16.65, 16.65), color);
        }
        Icon::Star => {
            let pts: Vec<Pos2> = STAR_POINTS.iter().map(|&(x, y)| grid.at(x, y)).collect();
            if filled {
                painter.add(Shape::convex_polygon(
                    pts.clone(),
                    color,
                    Stroke::new(grid.width(), color),
                ));
            }
            stroke_path(painter, &grid, &STAR_POINTS, color, true);
            let _ = pts;
        }
        Icon::GripVertical => {
            for x in [9.0, 15.0] {
                for y in [5.0, 12.0, 19.0] {
                    fill_circle(painter, &grid, (x, y), 1.1, color);
                }
            }
        }
        Icon::Copy => {
            stroke_rect(painter, &grid, (9.0, 9.0), (22.0, 22.0), color);
            stroke_path(
                painter,
                &grid,
                &[
                    (5.0, 15.0),
                    (4.0, 15.0),
                    (2.0, 13.0),
                    (2.0, 4.0),
                    (4.0, 2.0),
                    (13.0, 2.0),
                    (15.0, 4.0),
                    (15.0, 5.0),
                ],
                color,
                false,
            );
        }
        Icon::ArrowUp => {
            stroke_line(painter, &grid, (12.0, 19.0), (12.0, 5.0), color);
            stroke_path(
                painter,
                &grid,
                &[(19.0, 12.0), (12.0, 5.0), (5.0, 12.0)],
                color,
                false,
            );
        }
        Icon::ArrowDown => {
            stroke_line(painter, &grid, (12.0, 5.0), (12.0, 19.0), color);
            stroke_path(
                painter,
                &grid,
                &[(5.0, 12.0), (12.0, 19.0), (19.0, 12.0)],
                color,
                false,
            );
        }
        Icon::ChevronLeft => {
            stroke_path(
                painter,
                &grid,
                &[(15.0, 18.0), (9.0, 12.0), (15.0, 6.0)],
                color,
                false,
            );
        }
        Icon::ChevronRight => {
            stroke_path(
                painter,
                &grid,
                &[(9.0, 18.0), (15.0, 12.0), (9.0, 6.0)],
                color,
                false,
            );
        }
        Icon::ChevronUp => {
            stroke_path(
                painter,
                &grid,
                &[(18.0, 15.0), (12.0, 9.0), (6.0, 15.0)],
                color,
                false,
            );
        }
        Icon::ChevronDown => {
            stroke_path(
                painter,
                &grid,
                &[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)],
                color,
                false,
            );
        }
        Icon::Play => {
            let pts: Vec<Pos2> = [(7.0, 4.0), (20.0, 12.0), (7.0, 20.0)]
                .iter()
                .map(|&(x, y)| grid.at(x, y))
                .collect();
            painter.add(Shape::convex_polygon(
                pts,
                color,
                Stroke::new(grid.width(), color),
            ));
        }
        Icon::Music => {
            stroke_path(
                painter,
                &grid,
                &[(9.0, 18.0), (9.0, 5.0), (21.0, 3.0), (21.0, 16.0)],
                color,
                false,
            );
            stroke_circle(painter, &grid, (6.0, 18.0), 3.0, color);
            stroke_circle(painter, &grid, (18.0, 16.0), 3.0, color);
        }
        Icon::Image => {
            stroke_rect(painter, &grid, (3.0, 3.0), (21.0, 21.0), color);
            stroke_circle(painter, &grid, (9.0, 9.0), 2.0, color);
            stroke_path(
                painter,
                &grid,
                &[(21.0, 15.0), (16.0, 10.0), (5.0, 21.0)],
                color,
                false,
            );
        }
        Icon::Type => {
            stroke_path(
                painter,
                &grid,
                &[(4.0, 7.0), (4.0, 3.0), (20.0, 3.0), (20.0, 7.0)],
                color,
                false,
            );
            stroke_line(painter, &grid, (12.0, 3.0), (12.0, 21.0), color);
            stroke_line(painter, &grid, (9.0, 21.0), (15.0, 21.0), color);
        }
        Icon::Video => {
            stroke_rect(painter, &grid, (2.0, 6.0), (16.0, 18.0), color);
            stroke_path(
                painter,
                &grid,
                &[(16.0, 10.5), (22.0, 7.0), (22.0, 17.0), (16.0, 13.5)],
                color,
                false,
            );
            let pts: Vec<Pos2> = [(8.0, 9.5), (13.0, 12.0), (8.0, 14.5)]
                .iter()
                .map(|&(x, y)| grid.at(x, y))
                .collect();
            painter.add(Shape::convex_polygon(
                pts,
                color,
                Stroke::new(grid.width() * 0.6, color),
            ));
        }
        Icon::X => {
            stroke_line(painter, &grid, (18.0, 6.0), (6.0, 18.0), color);
            stroke_line(painter, &grid, (6.0, 6.0), (18.0, 18.0), color);
        }
        Icon::Check => {
            stroke_path(
                painter,
                &grid,
                &[(20.0, 6.0), (9.0, 17.0), (4.0, 12.0)],
                color,
                false,
            );
        }
        Icon::Plus => {
            stroke_line(painter, &grid, (12.0, 5.0), (12.0, 19.0), color);
            stroke_line(painter, &grid, (5.0, 12.0), (19.0, 12.0), color);
        }
        Icon::Minus => {
            stroke_line(painter, &grid, (5.0, 12.0), (19.0, 12.0), color);
        }
        Icon::WindowMaximize => {
            stroke_rect(painter, &grid, (5.0, 5.0), (19.0, 19.0), color);
        }
    }
}

/// Botão só com ícone (15px), com fundo sutil em hover/pressão — sem animação,
/// para não atrasar ações repetidas ao longo do dia. Alvo mínimo 28×24px.
pub fn icon_button(ui: &mut Ui, icon: Icon, filled: bool, tooltip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(28.0, 24.0), Sense::click());
    let color = if filled {
        crate::editor::ACCENT
    } else {
        ui.visuals().strong_text_color()
    };
    if response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, 4.0, ui.visuals().selection.bg_fill);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let icon_rect = Rect::from_center_size(rect.center(), vec2(15.0, 15.0));
    paint(ui.painter(), icon_rect, icon, color, filled);
    response.on_hover_text(tooltip)
}

/// Reserva um espaço quadrado e desenha o ícone (para usar antes de um
/// botão com texto ou dentro de rótulos pintados manualmente).
pub fn icon_slot(ui: &mut Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint(ui.painter(), rect, icon, color, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn paints_every_icon_without_panicking() {
        egui::__run_test_ui(|ui| {
            for icon in [
                Icon::Search,
                Icon::Star,
                Icon::GripVertical,
                Icon::Copy,
                Icon::ArrowUp,
                Icon::ArrowDown,
                Icon::ChevronLeft,
                Icon::ChevronRight,
                Icon::ChevronUp,
                Icon::ChevronDown,
                Icon::Play,
                Icon::Music,
                Icon::Image,
                Icon::Type,
                Icon::Video,
                Icon::X,
                Icon::Check,
                Icon::Plus,
            ] {
                let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(16.0, 16.0));
                paint(ui.painter(), rect, icon, Color32::WHITE, false);
                paint(ui.painter(), rect, icon, Color32::WHITE, true);
                let _ = icon_button(ui, icon, false, "teste");
                icon_slot(ui, icon, 16.0, Color32::WHITE);
            }
        });
    }
}
